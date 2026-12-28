"""Replay an evolving 17-node intrusive graph with an independent identity permutation."""
from pathlib import Path
import subprocess as sp, tempfile, json, time, statistics, sys, hashlib, re

src=Path(__file__).resolve().parent/'cases/regions'
c=r'''
#include "layout.h"
#include <stdio.h>
unsigned observe(struct Item *,struct Item *,unsigned);
unsigned ring(struct Item *,struct Item *);
int main(void){
    struct Item nodes[17];
    printf("%zu\n",sizeof(struct Item));
    for(unsigned i=0;i<17;i++){
        nodes[i].next=&nodes[(i+1)%17];nodes[i].parent=&nodes[(i+8)%17];nodes[i].value=i;
    }
    unsigned s=243;
    for(unsigned i=0;i<2000000;i++){
        struct Item *a=&nodes[s%17],*b=&nodes[(s>>8)%17];
        s=s*1664525u+1013904223u;
        s^=touch(a,b,s);
        s+=observe(b,a,i);
        if(i%3==0)s^=ring(a,b);
        if(i<512 || i==1999999){
            printf("%u",s);
            for(unsigned j=0;j<17;j++)printf(" %u,%td,%td",nodes[j].value,nodes[j].next-nodes,nodes[j].parent-nodes);
            puts("");
        }
    }
}'''
rust=r'''
use reconstructed::*;
fn slot(i:usize)->usize{(i*5+2)%17}
fn id(i:usize)->usize{((i+15)*7)%17}
fn main(){
    let mut nodes=[NODE::default();17];
    println!("{}",std::mem::size_of::<NODE>());
    for i in 0..17{nodes[slot(i)]=NODE{v_next:slot((i+1)%17),v_parent:slot((i+8)%17),v_value:i as u32};}
    let mut s=243u32;
    for i in 0..2000000u32{
        let a=slot(s as usize%17);
        let b=slot((s>>8) as usize%17);
        s=s.wrapping_mul(1664525).wrapping_add(1013904223);
        s^=api_touch(&mut nodes,a,b,s);
        s=s.wrapping_add(api_observe(&mut nodes,b,a,i));
        if i%3==0{s^=api_ring(&mut nodes,a,b);}
        if i<512 || i==1999999{
            print!("{s}");
            for j in 0..17{let x=nodes[slot(j)];print!(" {},{},{}",x.v_value,id(x.v_next),id(x.v_parent));}
            println!();
        }
    }
}'''
with tempfile.TemporaryDirectory() as tmp:
    t=Path(tmp)
    r=json.loads(sp.check_output([Path(sys.argv[1]).resolve(),'verify',src,'-o',t/'store','--trust','--json']))
    lib=(t/'store/runs'/r['revision']/'verified/src/lib.rs').read_text()
    node=re.search(r'pub struct (Slot_\w+)',lib)[1]
    (t/'main.c').write_text(c)
    (t/'run.rs').write_text(rust.replace('NODE',node))
    def cmd(*args):sp.run(args,cwd=t,check=True)
    cmd('clang','-O3','-std=c11','-I',src,src/'writer.c',src/'client.c','main.c','-o','c')
    def compile_rs(code,out):
        (t/'lib.rs').write_text(code)
        cmd('rustc','-O','--edition=2021','--crate-type=lib','--crate-name=reconstructed','lib.rs')
        cmd('rustc','-O','--edition=2021','run.rs','--extern','reconstructed=libreconstructed.rlib','-o',out)
    compile_rs(lib,'rust')
    plain=rust.replace('(i*5+2)%17','i').replace('((i+15)*7)%17','i')
    (t/'run.rs').write_text(plain.replace('NODE',node))
    compile_rs(lib,'direct')
    times={'c':[],'rust':[],'direct':[]}
    sizes={}
    expected=None
    for k in range(10):
        order=['c','rust','direct']
        for name in order[k%3:]+order[:k%3]:
            start=time.perf_counter_ns()
            raw=sp.check_output([t/name])
            elapsed=(time.perf_counter_ns()-start)/1e6
            z,rows=raw.split(b'\n',1)
            sizes[name]=int(z)
            if expected is None:expected=rows
            assert rows==expected
            if k:times[name].append(round(elapsed,3))
    compile_rs(lib.replace('region[v_b].v_parent = v_a;', 'region[v_b].v_parent = v_b;'),'mutant')
    bad=sp.check_output([t/'mutant']).splitlines()[1:]
    mismatch=sum(x!=y for x,y in zip(bad,expected.splitlines(),strict=True))
    assert mismatch>0
    report=dict(node_bytes=sizes,times_ms=times,median_ms={x:statistics.median(y) for x,y in times.items()},
                snapshot_count=len(bad),mutant_differences=mismatch,sha256=hashlib.sha256(expected).hexdigest())
    Path(sys.argv[2]).write_text(json.dumps(report,indent=2)+'\n')
