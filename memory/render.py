"""Generate the self-contained engineering reference with a real transition log."""
import json,subprocess,html,re
from pathlib import Path
base=Path(__file__).resolve().parent
log=json.loads((base/'results/timeline.json').read_text())
doc=(base/'DESIGN.md').read_text()+'\n\n'+(base/'RESULTS.md').read_text()+'\n\n'+(base/'RESEARCH.md').read_text()
body=subprocess.check_output(['pandoc','-f','markdown+pipe_tables','-t','html5','--section-divs','--wrap=none'],input=doc.encode()).decode()
body=re.sub('<colgroup>.*?</colgroup>','',body,flags=re.S)
body=re.sub('<table[^>]*>','<div class="overflow"><table>',body).replace('</table>','</table></div>')
body=re.sub(r'<a href="(?!https?)[^"]+">(.*?)</a>',r'\1',body)
body=body.replace('<p>MEMORYFIGURE</p>',(base/'figure.html').read_text())
code=(base/'results/generated.rs').read_text()
body=body.replace('<p>CODEHERE</p>','<details><summary>Inspect the complete generated Rust library</summary><pre>'+html.escape(code)+'</pre></details>')
result=(base/'layout.html').read_text().replace('BODYHERE',body).replace('TRACEHERE',json.dumps(log))
(base.parent/'PortC_Memory_Model_Design.html').write_text(result)
