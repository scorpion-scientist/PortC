//! A complete local lifetime with two counted traversals and no aliases.
//! Match declaration identities, never local spellings. No effectful fill expressions.
use super::*;

fn automatic(stmt: &N) -> Result<&N> {
    ensure!(
        kind(stmt) == "DeclStmt" && kids(stmt).len() == 1,
        "one local per binding"
    );
    let v = &kids(stmt)[0];
    ensure!(
        kind(v) == "VarDecl" && field(v, "storageClass").is_empty() && kids(v).len() == 1,
        "initialized automatic required"
    );
    Ok(v)
}
fn direct(n: &N, name: &str) -> bool {
    let callee = strip(&n["inner"][0]);
    kind(n) == "CallExpr"
        && kids(n).len() == 2
        && refer(callee) == name
        && kind(&callee["referencedDecl"]) == "FunctionDecl"
}
fn traversal<'a>(n: &'a N, count: &str) -> Result<(&'a str, &'a N)> {
    let k = kids(n);
    ensure!(
        kind(n) == "ForStmt" && k.len() == 5,
        "require two complete for loops"
    );
    let i = automatic(&k[0])?;
    let zero = strip(&i["inner"][0]);
    let id = field(i, "id");
    ensure!(
        ty(i) == "unsigned int"
            && kind(zero) == "IntegerLiteral"
            && field(zero, "value") == "0"
            && op(&k[2]) == "<"
            && ref_id(&k[2]["inner"][0]) == id
            && ref_id(&k[2]["inner"][1]) == count
            && op(&k[3]) == "++"
            && ref_id(&k[3]["inner"][0]) == id,
        "unbounded or non-unit stride"
    );
    Ok((id, singleton(&k[4])))
}
fn element(n: &N, base: &str, index: &str) -> bool {
    let n = strip(n);
    kind(n) == "ArraySubscriptExpr"
        && ref_id(&n["inner"][0]) == base
        && ref_id(&n["inner"][1]) == index
}

impl Lower<'_> {
    pub(super) fn owned(&mut self, body: &N) -> Result<Option<(String, usize)>> {
        let [storage, guard, fill, acc, consume, release, ret] = kids(body) else {
            return Ok(None);
        };
        if kind(storage) != "DeclStmt" || !direct(release, "free") {
            return Ok(None);
        }
        let ptr = automatic(storage)?;
        let base = field(ptr, "id");
        let alloc = strip(&ptr["inner"][0]);
        ensure!(
            ty(ptr) == "unsigned int *"
                && direct(alloc, "malloc")
                && ref_id(&release["inner"][1]) == base,
            "unproven allocation and release pair"
        );
        let bytes = strip(&alloc["inner"][1]);
        ensure!(
            op(bytes) == "*" && ty(bytes) == "unsigned long",
            "unproven allocation extent"
        );
        let (mut len, mut size) = (&bytes["inner"][0], &bytes["inner"][1]);
        if kind(strip(len)) == "UnaryExprOrTypeTraitExpr" {
            std::mem::swap(&mut len, &mut size);
        }
        let size = strip(size);
        let operand = strip(&size["inner"][0]);
        ensure!(
            kind(size) == "UnaryExprOrTypeTraitExpr"
                && field(size, "name") == "sizeof"
                && op(operand) == "*"
                && ref_id(&operand["inner"][0]) == base,
            "unknown element extent"
        );
        let count = ref_id(len);
        let var = self.var(strip(len))?;
        let position = self
            .params
            .iter()
            .position(|p| local(&p.name) == var && p.rust == "u32")
            .context("unsigned count parameter required")?;
        let check = strip(&guard["inner"][0]);
        let failure = singleton(&guard["inner"][1]);
        ensure!(
            kind(guard) == "IfStmt"
                && kids(guard).len() == 2
                && op(check) == "!"
                && ref_id(&check["inner"][0]) == base
                && kind(failure) == "ReturnStmt"
                && kind(strip(&failure["inner"][0])) == "IntegerLiteral",
            "allocation failure must return a constant"
        );
        let denied = self.expr(&failure["inner"][0])?;
        let (i, write) = traversal(fill, count)?;
        ensure!(
            op(write) == "=" && element(&write["inner"][0], base, i),
            "incomplete element initialization"
        );
        self.vars.insert(i.into(), "index".into());
        let rhs = &write["inner"][1];
        let mut impure = false;
        walk(rhs, &mut |n| {
            impure |= kind(n) == "CallExpr" || ref_id(n) == base
        });
        ensure!(!impure, "possible alias or side effect in initialization");
        let value = self.expr(rhs)?;
        let sum = automatic(acc)?;
        let (j, fold) = traversal(consume, count)?;
        let target = field(sum, "id");
        ensure!(
            ty(sum) == "unsigned int"
                && kind(fold) == "CompoundAssignOperator"
                && ref_id(&fold["inner"][0]) == target
                && element(&fold["inner"][1], base, j)
                && kind(ret) == "ReturnStmt"
                && ref_id(&ret["inner"][0]) == target,
            "unproven collection consumption"
        );
        let init = &sum["inner"][0];
        ensure!(
            kind(strip(init)) == "IntegerLiteral",
            "require constant initial state"
        );
        let start = self.expr(init)?;
        let reduce = self.binary(
            op(fold).trim_end_matches('='),
            "state".into(),
            "item".into(),
            "u32",
        )?;
        self.req.insert("length 1..=64, standard allocator, equal allocation outcomes, no allocator or errno observations. Denial path not differentially exercised".into());
        Ok(Some((
            format!(
                "{{let mut buffer=Vec::<u32>::new();
            if buffer.try_reserve_exact({var} as usize).is_err(){{return {denied};}}
            for index in 0..{var} {{buffer.push({value});}}
            buffer.into_iter().fold({start},|state,item|{reduce})}}"
            ),
            position,
        )))
    }
}
