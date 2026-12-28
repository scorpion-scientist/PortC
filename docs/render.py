"""Build the offline reference from the design and release ledger."""
from pathlib import Path
import subprocess, re, html
root = Path(__file__).resolve().parents[1]
text = (root/'docs/design.md').read_text().replace('@@STATUS@@',(root/'docs/release.md').read_text())

def diagram(m):
    kind=m.group(1)
    if kind.startswith('SEQ'):
        caption='Sequence · One revision'
        labels=['Coordinator','Compiler','C oracle','Rust verifier','Store']
        edges=[(0,1,'extract and lower'),(1,0,'typed expressions'),(0,2,'compile and execute'),(0,3,'replay equal inputs'),(3,0,'observed differences'),(0,4,'commit complete evidence')]
        x=lambda i:90+175*i
        body=''.join(f'<text x="{x(i)}" y="24">{n}</text><path d="M{x(i)} 36v265" stroke-dasharray="3 4"/>' for i,n in enumerate(labels))
        for i,(a,b,label) in enumerate(edges):
            y=76+i*42
            body+=f'<text x="{(x(a)+x(b))/2}" y="{y-9}">{label}</text><path class="arrow" d="M{x(a)} {y}H{x(b)}"/>'
        height=310
    else:
        caption,words=kind[5:].split(' | ')
        body='';height=211
        for i,w in enumerate(words.split(' > ')):
            x=17+(i if i<3 else 5-i)*300;y=12+115*(i//3)
            body+=f'<rect x="{x}" y="{y}" width="236" height="64" rx="10"/><text x="{x+118}" y="{y+38}">{w}</text>'
            if i<2:body+=f'<path class="arrow" d="M{x+236} {y+32}h58"/>'
            if i==2:body+=f'<path class="arrow" d="M{x+118} {y+64}v44"/>'
            if 3<=i<5:body+=f'<path class="arrow" d="M{x} {y+32}h-58"/>'
    return f'<figure><figcaption>{caption}</figcaption><svg viewBox="0 0 875 {height}" role="img" aria-label="{caption}">{body}</svg></figure>'

doc=subprocess.check_output(['pandoc','-f','markdown+pipe_tables+raw_html','-t','html5','--wrap=none','--section-divs'],input=text.encode()).decode()
doc=re.sub(r'<p>\[((?:FLOW|SEQ)[^\]]+)\]</p>',diagram,doc)
doc=re.sub(r'<colgroup>.*?</colgroup>','',doc,flags=re.S)
doc=re.sub(r'<table[^>]*>','<div class="scroll"><table>',doc).replace('</table>','</table></div>')
assert doc.count('<figure>')==5
(root/'PortC_Software_Design_Document.html').write_text((root/'docs/design.template').read_text().replace('@@CONTENT@@',doc))

