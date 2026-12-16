import csv,statistics,json
from pathlib import Path
def stats(vals):
 v=sorted(vals)
 if len(v)<2:return {}
 q=statistics.quantiles(v,n=100,method="inclusive")
 return {k:round(x,3) for k,x in dict(samples=len(v),mean=statistics.mean(v),fps=1000/statistics.mean(v),p95=q[94],p99=q[98],max=max(v)).items()}
out={}
for d in sorted(Path("results").glob("*-[12]")):
 v=list(csv.DictReader((d/"frame-times.csv").open()))
 f=[float(r["interval_ms"]) for r in v]
 play=[float(r["interval_ms"]) for r in v if 42<=float(r['estimated_end_elapsed_seconds'])<68]
 out[d.name]=dict(all=stats(f),play=stats(play),startup=json.loads((d/'metrics.json').read_text())['startup_elapsed_seconds'])
 print(d.name,out[d.name])
for group in ('before','after'):
 for seg in ('play','all'):
  rows=[s[seg] for k,s in out.items() if k.startswith(group) and s[seg]]
  if rows:print(group,seg,{key:round(statistics.mean([s[key] for s in rows]),3) for key in rows[0]})
for group in ('before','after'):
 samples=[]
 for d in sorted(Path("results").glob(group+"-[12]")):
  with (d/"frame-times.csv").open() as f:
   rows=list(csv.DictReader(f))
  samples.extend(float(r["interval_ms"]) for r in rows if 59<float(r['estimated_end_elapsed_seconds'])<108)
 if samples: print(group,'running',stats(samples))

import re
for d in sorted(Path("results").glob("*-[12]")):
 log=(d/'emulator.log').read_text(errors='replace')
 def during(pattern):
  return [int(v) for t,v in re.findall(r'\[\s*([\d.]+)\].*'+pattern,log) if 59<float(t)<108]
 calls=during(r'ES2-MEASURE frame=\d+ calls=(\d+)')
 upload=during(r'OVERLAY-UPLOAD bytes=(\d+)')
 print('GL-REPORT',d.name,'median calls',statistics.median(calls) if calls else 0,'uploaded bytes',sum(upload),'uploads',len(upload),'verified',log.count("GPU present path verified"))
