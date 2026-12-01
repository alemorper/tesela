import subprocess, io
out = subprocess.run(["cargo","deny","list","--format","tsv"],capture_output=True,text=True,encoding="utf-8").stdout.splitlines()
hdr = out[0].split("\t")[1:]
rows=[]
for line in out[1:]:
    cols=line.split("\t")
    name=cols[0]
    if name.startswith("tesela") or name.startswith("mock-tables"): continue
    lic=[hdr[i] for i,v in enumerate(cols[1:]) if v.strip()=="X"]
    rows.append((name," / ".join(lic)))
md=["# Avisos de componentes de terceros","",
"Tesela incluye los componentes siguientes bajo sus propias licencias. Los textos completos de licencia",
"se encuentran en el codigo fuente de cada crate (`~/.cargo/registry`) y en `ui/node_modules` para la",
"interfaz (React, Vite en desarrollo). Regenerar con `python scripts/notices.py` antes de cada version.","",
"| Componente | Licencia(s) |","|---|---|"]
md+= [f"| {n} | {l} |" for n,l in rows]
io.open("THIRD_PARTY_NOTICES.md","w",encoding="utf-8",newline="\n").write("\n".join(md)+"\n")
print(len(rows))
