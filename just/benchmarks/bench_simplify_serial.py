# /// script
# requires-python = ">=3.12"
# ///
"""Generate the fixed serial simplify controls; time with bench_fu_serial.py."""

import json
from pathlib import Path

import sympy_bela.sympy as s
from sympy_bela._engine import set_num_threads

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "target/simplify-serial-3/cases.json"
set_num_threads(1)
corpus = ROOT / "target/fu-serial/corpus.json"
if not corpus.exists():
    from bench_fu_serial import generate

    generate(corpus)
cases = json.loads(corpus.read_text(encoding="utf-8"))
for degree in (32, 64):
    z = s.Symbol("transfer_s", positive=True)
    p = sum((k + 1) * z**k for k in range(degree + 1))
    common = sum(z**k for k in range(13))
    e = s.expand(p * common) / s.expand((z**2 + 2 * z + 3) * common)
    cases.append({"name": f"rational-dense-{degree}", "srepr": s.srepr(e)})
OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(cases, indent=2), encoding="utf-8", newline="\n")
