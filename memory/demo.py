"""Assemble an end-to-end traced client and retain portable evidence."""
from pathlib import Path
from tempfile import TemporaryDirectory
import json,sys,shutil,subprocess as sp
base=Path(__file__).resolve().parent
with TemporaryDirectory() as tmp:
    src=Path(tmp)/'regions'
    shutil.copytree(base/'cases/regions',src)
    (src/'main.c').write_text(r'''
#include "layout.h"
#include <stdio.h>
unsigned ring(struct Item *,struct Item *);
int main(void){
    struct Item a={0},b={0},c={0};
    a.next=&b;a.parent=&c;
    b.next=&c;b.parent=&a;
    c.next=&a;c.parent=&b;
    ring(&a,&b);
    touch(&a,&c,27u);
    printf("%u %d\n",a.value,c.parent==&a);
    return 0;
}
''')
    store=Path(tmp)/"db"
    r=json.loads(sp.check_output([Path(sys.argv[1]).resolve(),'migrate',src,'--trust','--trace','--verify','-o',store,'--json']))
    assert r['stats']['verified']==8 and r['traces'][0]['neutral']
    root=store/'runs'/r['revision']
    trace=root/'trace/0'
    assert (trace/'stdout').read_text()=='27 1\n'
    edges=json.loads((trace/'relations.json').read_text())
    objects=json.loads((trace/'objects.json').read_text())
    slots=[o['id'] for o in objects if o['size']==24 and o['creator']=='main']
    assert len(slots)==3
    subgraph=[x for x in edges if x['slot'][0] in slots and x['target'][0] in slots]
    assert len(subgraph)==10
    details=dict(objects=slots,edges=subgraph,events=r['traces'][0]['events'],stdout='27 1',
                 functions=r['stats']['functions'],verified=r['stats']['verified'])
    out=Path(sys.argv[2])
    out.mkdir(parents=True,exist_ok=True)
    (out/'timeline.json').write_text(json.dumps(details,indent=2)+'\n')
    shutil.copyfile(root/'verified/src/lib.rs',out/'generated.rs')
    facts=json.loads((root/'memory.json').read_text())
    (out/'touch.json').write_text(json.dumps(next(x for x in facts['functions'] if x['symbol']=='touch'),indent=2)+'\n')
