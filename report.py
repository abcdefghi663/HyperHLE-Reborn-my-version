import re,collections
from pathlib import Path
for f in Path('results').glob('*/emulator.log'):
 calls=collections.Counter(); times=collections.Counter()
 for line in f.read_text(errors='replace').splitlines():
  m=re.search(r'\[\s*([\d.]+)\].*RUNTIME-PROFILE category=(\S+) calls=(\d+) self_ms=([\d.]+)',line)
  if not m or not 59<float(m[1])<108:continue
  calls[m[2]]+=int(m[3])
  times[m[2]]+=float(m[4])
 print(f.parent.name,'timing',times.most_common(16))
 print(f.parent.name,'calls',calls.most_common(28))
