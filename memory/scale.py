"""Fan-out of actual aliasable two-root memory calls, separate source files."""
import hashlib, json, subprocess as sp, tempfile, time, sys
from pathlib import Path
baseline, feature, output = map(Path,sys.argv[1:4])
repeat="--repeat" in sys.argv
rows=[]
with tempfile.TemporaryDirectory() as tmp:
    src=Path(tmp)
    (src/'write.c').write_text('unsigned write_pair(unsigned *d,unsigned *s,unsigned x){*d=x;return *s;}')
    def leaf(i,edit=False):
        arg="b,a" if edit else "a,b"
        (src/f'part{i}.c').write_text('unsigned write_pair(unsigned *,unsigned *,unsigned);\n'
            f'unsigned f{i}(unsigned *a,unsigned *b,unsigned x){{return write_pair({arg},x);}}')
    def trial(binary,label,mode,j,n):
        with tempfile.TemporaryDirectory() as store:
            def invoke(stage,clean=False):
                before=time.monotonic()
                r=json.loads(sp.check_output([binary,mode,src,'--trust','--json','-o',store,'-j',str(j)]
                             +(['--clean'] if clean else [])))
                stats=r['stats']
                assert stats['functions']==n
                root=Path(store)/'runs'/r['revision']
                lib=root/('verified' if mode=='verify' else 'candidate')/'src/lib.rs'
                digest=hashlib.sha256(lib.read_bytes()).hexdigest() if lib.exists() else None
                if binary==feature:
                    assert stats['compiled']==n
                    if mode=='verify': assert stats['verified']==n
                decision=hashlib.sha256(json.dumps([(x['name'],x['decision'],(x['evidence'] or {}).get('digest_c'))
                       for x in r['decisions']]).encode()).hexdigest()
                row=dict(binary=label,mode=mode,stage=stage,seconds=round(time.monotonic()-before,3),
                         source=digest,decisions=decision,metrics=stats)
                rows.append(row)
                output.write_text(json.dumps(rows,indent=2)+'\n')
                print(label,n,j,stage,row['seconds'],flush=True)
                return digest,decision
            cold=invoke('cold')
            if mode=='verify':
                assert cold==invoke("warm")
                leaf(1,True)
                delta=invoke("leaf")
                assert delta!=cold and delta==invoke("clean",True)
                leaf(1)
            return cold
    for i in range(1,48):leaf(i)
    if not repeat: trial(feature,'feature','verify',2,48)
    for i in range(48,1000):leaf(i)
    if not repeat: trial(baseline,'baseline','translate',2,1000)
    parallel=trial(feature,'feature','translate',2,1000)
    if not repeat: assert parallel==trial(feature,'feature','translate',1,1000)
