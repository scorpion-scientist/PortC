"""Measure private translation and replay the existing dynamic workloads."""
import json, subprocess as sp, sys, tempfile, time
from pathlib import Path
root = Path(__file__).resolve().parents[1]
binary = Path(sys.argv[1]).resolve()
out = {}
for folder in ['memory/cases/regions','memory/cases/holds','examples/records','examples/buffer','examples/graph','examples/lifetime','examples/queue','memory/cases/protocol']:
    with tempfile.TemporaryDirectory() as tmp:
        mode='trace' if folder.split('/')[-1] in ['graph','lifetime','queue','protocol'] else 'verify'
        start=time.monotonic()
        data=json.loads(sp.check_output([binary,mode,root/folder,'--trust','--json','-o',tmp]))
        out[folder]=dict(wall=round(time.monotonic()-start,4),stats=data['stats'],
            cases=[(e['name'],e['decision'],e['representation'],(e['evidence'] or {}).get('cases')) for e in data['decisions']],
            events=[t['events'] for t in data['traces']])
        dest=Path(tmp)/'runs'/data['revision']
        if folder.endswith('/protocol') and (dest/'trace/0/relations.json').exists():
            out[folder]['histories']=[dict(stdout=(dest/'trace'/str(i)/'stdout').read_text(),
              objects=[o for o in json.loads((dest/'trace'/str(i)/'objects.json').read_text()) if o['kind']=='heap'],
              intervals=json.loads((dest/'trace'/str(i)/'relations.json').read_text())) for i in range(2)]
        if (dest/'memory.json').exists():
            out[folder]['memory_bytes']=(dest/'memory.json').stat().st_size
Path(sys.argv[2]).write_text(json.dumps(out,indent=2)+'\n')
