"""Operational regression tests. Run with assertions enabled on trusted fixtures."""
from pathlib import Path
import json, subprocess as sp, tempfile, sys, shutil
binary=Path(sys.argv[1]).resolve()
here=Path(__file__).resolve().parent
def call(source,mode,store):
    r=json.loads(sp.check_output([binary,mode,source,'-o',store,'--trust','--json']))
    d=store/'runs'/r['revision']
    mm=json.loads(sp.check_output([binary,'memory',store]))
    assert mm==json.loads((d/'memory.json').read_text())
    return d,r,{x['symbol']:x for x in mm['functions']}

with tempfile.TemporaryDirectory() as folder:
    t=Path(folder)
    d,r,f=call(here/'cases/regions','verify',t/'regions')
    assert r['stats']['verified']==8 and r['stats']['comparisons']==33534
    for name,row in f.items():
        choices=row['synthesis']['alternatives']
        assert [a['name'] for a in choices if not a['reasons']][0]==row['synthesis']['selected']
    assert f['identify']['synthesis']['selected'].startswith("shared")
    assert f['touch']['id'] in f['relink']['static']['callees']
    assert 'write' in f['pass']['inferred']['transitive_roles']
    assert 'write' not in f['pass']['inferred']['local_roles']
    lib=(d/'verified/src/lib.rs').read_text()
    assert '#![forbid(unsafe_code)]' in lib and lib.count('pub struct Slot_')==1
    d,r,f=call(here/'cases/holds','verify',t/'holds')
    assert r['stats']['verified']==0 and f['recursive']['inferred']['recursive']
    for name,role in [('maybe_drop','destroy'),('choose','guard'),('callback','unknown_dispatch'),
                      ('synchronized_write','synchronization'),('count','atomic'),
                      ('send_to_thread','thread_transfer'),('recursive','outside_graph')]:
        assert role in f[name]['inferred']['transitive_roles'],(name,f[name])
    d,r,f=call(here/'cases/protocol','trace',t/'ownership')
    assert [x['heap_epochs'] for x in r['traces']]==[0,1]
    for i,expected in enumerate(['42','17']):
        root=d/'trace'/str(i)
        assert (root/'stdout').read_text().strip()==expected
        relations=json.loads((root/'relations.json').read_text())
        assert relations and all(x['end'] is None or x['start']<x['end'] for x in relations)
        if i:
            objects=json.loads((root/'objects.json').read_text())
            heap,=[o for o in objects if o['kind']=='heap']
            assert heap['creator']=='acquire' and heap['releaser']=='finish'
            assert any(objects[e['slot'][0]]['kind']=='static' and e['target'][0]==heap['id']
                       and e['reason']=='overwritten' for e in relations)
    # Renaming cannot be used as a rule. A callee change must remove its caller.
    src=t/'renamed'
    shutil.copytree(here/'cases/regions',src)
    for p in src.iterdir():
        p.write_text(p.read_text().replace('Item','Record').replace('touch','route').replace('next','side'))
    out=t/'recheck'
    _,r,_=call(src,'verify',out)
    assert r['stats']['verified']==8
    p=src/'writer.c'
    p.write_text(p.read_text().replace('a->side = b;', 'if(x) a->side=b;'))
    assert sp.run([binary,'memory',out],capture_output=True).returncode
    _,r,f=call(src,'verify',out)
    assert r['stats']['verified']==6 and r['stats']['cache_hits']==1
    assert f['relink']['synthesis']['verdict']=='unresolved'
    assert f['route']['synthesis']['verdict']=='unsupported'
    # Refuse synchronization before launching an instrumented executable.
    src=t/'thread.c'
    src.write_text('#include <pthread.h>\nvoid *go(void *x){return x;} int main(void){pthread_t t;return pthread_create(&t,0,go,0);}')
    run=sp.run([binary,'trace',src,'--trust','-o',t/'concurrent'],capture_output=True)
    assert run.returncode and b'thread-safe recorder' in run.stderr
    # Same external name, different units and incompatible layout contract.
    src=t/'bad'
    src.mkdir()
    (src/'a.c').write_text('struct Z{unsigned x;struct Z *link;}; unsigned step(struct Z *a,struct Z *b){a->link=b;return b->x;}')
    (src/'b.c').write_text('struct Z{struct Z *link;unsigned x;}; unsigned step(struct Z *,struct Z *); unsigned run(struct Z *a,struct Z *b){return step(a,b);}')
    _,r,f=call(src,'analyze',t/'bad-graph')
    assert 'incompatible region contract' in f['run']['diagnosis']
print("Memory evidence, hold, transfer and incremental checks passed")
