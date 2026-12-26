"""Offline parity oracle for 777->763 PLAY_SERVERBOUND; no network, no dependencies."""
import json,re,sys
from pathlib import Path
src=Path(sys.argv[1]).read_text()
s=json.loads((Path(__file__).parent/"D4-reference.json").read_text())
table=re.search(r"const PLAY_SERVERBOUND:[^\n]*\n([\s\S]*?)\n\];",src)[1]
actual=[None if n=="None" else int(n[5:-1]) for n in re.findall(r"Some\(\d+\)|None",table)]
old=[s["names_763"][str(i)] for i in range(len(s["names_763"]))]
new=[s["names_764"][str(i)] for i in range(len(s["names_764"]))]
bridge=s["native_to_764"]
# Mathematical ID-shift oracle is independent of name lookups:
dropped=(7,11,29)
assert old==[name for i,name in enumerate(new) if i not in dropped]
assert len(s["native_names"])==69
assert len(actual)==69
matched=0
for i,x in enumerate(bridge):
    oracle=None if x is None or x in dropped else x-sum(d<x for d in dropped)
    assert actual[i]==oracle, (i,actual[i],oracle)
    if actual[i] is not None:
        assert old[actual[i]]==new[x]
        assert actual.index(actual[i])==i
        matched+=1
assert len(set(e for e in actual if e is not None))==49
for i,code,name in [(19,12,"close_window"),(35,25,"steer_boat"),(41,29,"block_dig"),(28,18,"keep_alive"),(30,20,"position"),(50,36,"resource_pack_receive"),(67,50,"use_item")]:
    assert actual[i]==code
    assert old[code]==name
print(f"OK width=69 offsets=69/69 label_parity={matched}/49 reverse={matched}/49 unmapped={actual.count(None)} anchors=7/7 checks={3+69+2*matched+1+14}")
