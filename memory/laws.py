"""Bounded, independent relational check for a three-object write-then-observe operation."""
from z3 import *
import json
n=3
idx=lambda i: BitVec(i,2)
valid=lambda x: ULT(x,n)
def choose(items,x):
    return If(x==0,items[0],If(x==1,items[1],items[2]))
slots=[idx(f'phi{i}') for i in range(n)]
perm=lambda x:choose(slots,x)
links=[idx(f'next{i}') for i in range(n)]
parents=[idx(f'parent{i}') for i in range(n)]
data=[BitVec(f'value{i}',32) for i in range(n)]
a,b=idx('a'),idx('b')
word=BitVec('x',32)
def encode(items):
    arr=K(BitVecSort(2),items[0])
    for k,v in zip(slots,items):
        arr=Store(arr,k,v)
    return arr
def compare(split=False):
    solver=Solver()
    solver.add(*map(valid,slots+links+parents+[a,b]),Distinct(slots))
    # Source identity and independent target slot indexing
    write,read=choose(links,a),choose(parents,b)
    original=[If(write==i,word,v) for i,v in enumerate(data)]
    target=encode(data)
    dest=Select(encode(list(map(perm,links))),perm(a))
    src=Select(encode(list(map(perm,parents))),perm(b))
    new=Store(target,dest,word)
    returned=Select(target if split else new,src)
    solver.add(Or(returned!=choose(original,read),
                  *[Select(new,k)!=v for k,v in zip(slots,original)]))
    outcome=solver.check()
    assert outcome==(sat if split else unsat)
    row={'counterexample_query':str(outcome)}
    if outcome==sat:
        m=solver.model()
        row['witness']={str(x):m.eval(x,model_completion=True).as_long() for x in slots+links+parents+data+[a,b,word]}
        assert is_true(m.eval(write==read))
    return row
print(json.dumps(dict(z3=get_version_string(),normal=compare(),stale_read=compare(True)),indent=2))
