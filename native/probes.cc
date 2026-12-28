// Offline IR rewriter. Only selected initialized values, simple synchronous C.
#include <fstream>
#include <llvm/IR/IRBuilder.h>
#include <llvm/IR/Module.h>
#include <llvm/IR/Verifier.h>
#include <llvm/IRReader/IRReader.h>
#include <llvm/Support/FileSystem.h>
#include <llvm/Support/SourceMgr.h>
#include <llvm/Transforms/Utils/ModuleUtils.h>
using namespace llvm;
int main(int argc, char **argv) {
  if (argc < 6)
    return 1;
  LLVMContext ctx;
  SMDiagnostic err;
  auto m = parseIRFile(argv[1], err, ctx);
  if (!m) {
    err.print("reader", errs());
    return 2;
  }
  auto &dl = m->getDataLayout();
  IRBuilder<> b(ctx);
  auto u = b.getInt64Ty();
  if (m->getNamedValue("portc_record")) {
    errs() << "reserved name portc_record";
    return 5;
  }
  auto sink =
      m->getOrInsertFunction("portc_record", b.getVoidTy(), u, u, u, u, u);
  uint64_t id = uint64_t(std::stoul(argv[4])) << 32;
  std::ofstream log(argv[3]);
  bool rich = std::string(argv[5]) == "full";
  auto word = [&](Value *v) -> Value * {
    if (!v)
      return b.getInt64(0);
    if (!v->getType()->isVoidTy() && !v->getType()->isTokenTy())
      v = b.CreateFreeze(v);
    auto t = v->getType();
    if (t->isPointerTy())
      return b.CreatePtrToInt(v, u);
    if (t->isIntegerTy())
      return b.CreateZExtOrTrunc(v, u);
    if (t->isDoubleTy())
      return b.CreateBitCast(v, u);
    if (t->isFloatTy())
      return b.CreateZExt(b.CreateBitCast(v, b.getInt32Ty()), u);
    return b.getInt64(0);
  };
  std::vector<Instruction *> orig;
  for (auto &f : *m)
    for (auto &bb : f)
      for (auto &i : bb)
        orig.push_back(&i);
  auto file = m->getSourceFileName();
  auto glob =
      Function::Create(FunctionType::get(b.getVoidTy(), false),
                       Function::InternalLinkage, "portc_globals", m.get());
  b.SetInsertPoint(BasicBlock::Create(ctx, "", glob));
  for (auto &g : m->globals())
    if (!g.isDeclaration() && !g.isConstant() && g.hasName() &&
        g.getValueType()->isSized()) {
      log << ++id << "\t" << file << "\t0\t<static>\tstatic\t"
          << g.getName().str() << "\n";
      b.CreateCall(sink, {b.getInt64(id), word(&g),
                          b.getInt64(dl.getTypeAllocSize(g.getValueType())),
                          b.getInt64(0), b.getInt64(0)});
    }
  b.CreateRetVoid();
  appendToGlobalCtors(*m, glob, 65000);
  for (auto i : orig) {
    if (argc > 6) {
      bool active = false;
      for (int j = 6; j < argc; ++j)
        active |= i->getFunction()->getName() == argv[j];
      if (!active)
        continue;
    }
    auto f = i->getFunction();
    auto where = i->getDebugLoc();
    int line = where ? where.getLine() : 0;
    auto emit = [&](std::string tag, Value *a = nullptr, Value *v = nullptr,
                    Value *n = nullptr, Value *d = nullptr,
                    std::string note = "-") {
      log << ++id << "\t" << file << "\t" << line << "\t" << f->getName().str()
          << "\t" << tag << "\t" << note << "\n";
      b.CreateCall(sink, {b.getInt64(id), word(a), word(v), word(n), word(d)});
    };
    b.SetInsertPoint(i);
    if (i == &*f->getEntryBlock().getFirstInsertionPt()) {
      emit("enter");
      for (auto &a : f->args())
        if (a.getType()->isPointerTy())
          emit("arg", &a, b.getInt64(a.getArgNo()));
    }
    if (auto r = dyn_cast<ReturnInst>(i)) {
      auto a = r->getReturnValue();
      emit(a && a->getType()->isPointerTy() ? "retp" : "ret", a);
    } else if (auto s = dyn_cast<StoreInst>(i)) {
      auto v = s->getValueOperand();
      auto t = v->getType();
      if (t->isPointerTy() || rich)
        emit(t->isPointerTy() ? "putp" : "put", s->getPointerOperand(), v,
             b.getInt64(dl.getTypeStoreSize(t)));
    } else if (auto l = dyn_cast<LoadInst>(i)) {
      auto t = l->getType();
      b.SetInsertPoint(i->getNextNode());
      if (t->isPointerTy() || rich)
        emit(t->isPointerTy() ? "getp" : "get", l->getPointerOperand(), l,
             b.getInt64(dl.getTypeStoreSize(t)));
    } else if (auto a = dyn_cast<AllocaInst>(i)) {
      if (a->isStaticAlloca()) {
        b.SetInsertPoint(i->getNextNode());
        emit("stack", a, b.getInt64(*a->getAllocationSize(dl)));
      }
    } else if (auto p = dyn_cast<GetElementPtrInst>(i)) {
      if (rich) {
        b.SetInsertPoint(i->getNextNode());
        emit("offset", p->getPointerOperand(), p);
      }
    } else if (auto c = dyn_cast<ICmpInst>(i)) {
      if (c->getOperand(0)->getType()->isPointerTy()) {
        b.SetInsertPoint(i->getNextNode());
        emit("compare", c->getOperand(0), c->getOperand(1), c, nullptr,
             c->getPredicateName(c->getPredicate()).str());
      }
    } else if (auto c = dyn_cast<CallInst>(i)) {
      auto callee = c->getCalledFunction();
      std::string k = callee ? callee->getName().str() : "*";
      auto a = [&](int j) { return c->getArgOperand(j); };
      if ((k == "malloc" && c->arg_size() == 1) ||
          (k == "calloc" && c->arg_size() == 2)) {
        b.SetInsertPoint(i->getNextNode());
        auto n = word(a(0));
        if (k == "calloc")
          n = b.CreateMul(n, word(a(1)));
        emit(k, c, n);
      } else if (k == "realloc" && c->arg_size() == 2) {
        auto old = word(a(0));
        b.SetInsertPoint(i->getNextNode());
        emit(k, c, a(1), old);
      } else if (k == "free" && c->arg_size() == 1)
        emit(k, a(0));
      else if (k.rfind("llvm.memcpy", 0) == 0 ||
               k.rfind("llvm.memmove", 0) == 0)
        emit("copy", a(0), a(1), a(2));
      else if (k.rfind("llvm.memset", 0) == 0)
        emit("fill", a(0), a(1), a(2));

      else if (k.rfind("llvm.", 0) != 0) {
        if (!callee)
          emit("indirect", c->getCalledOperand());
        for (unsigned j = 0; j < c->arg_size(); ++j)
          if (a(j)->getType()->isPointerTy())
            emit("pass", a(j), b.getInt64(j), nullptr, nullptr, k);
      }
    } else if (auto br = dyn_cast<BranchInst>(i)) {
      if (rich && br->isConditional())
        emit("branch", br->getCondition());
    }
  }
  if (verifyModule(*m, &errs()))
    return 3;
  std::error_code ec;
  raw_fd_ostream out(argv[2], ec, sys::fs::OF_None);
  if (ec)
    return 4;
  m->print(out, nullptr);
}
