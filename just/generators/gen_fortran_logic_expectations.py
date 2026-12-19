# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Reference-only certificate: print n-ary equivalence's established NNF.

Both 1.14 and pinned master incorrectly chain binary Fortran EQV. The
replacement prints 1.14's unmodified to_nnf result, not any bela output.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import hashlib
import json

import sympy as s
from sympy.logic import boolalg
from sympy.printing import codeprinter, fortran

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--check", action="store_true")
args = parser.parse_args()
root = Path(__file__).resolve().parents[2]
path = root / "tests/py/printing/data/fortran_logic_expectations.json"
assert s.__version__ == "1.14.0"
hashes = {
    name: hashlib.sha256(Path(module.__file__).read_bytes()).hexdigest()
    for name, module in [
        ("fortran", fortran),
        ("codeprinter", codeprinter),
        ("boolalg", boolalg),
    ]
}
assert (
    hashes["fortran"]
    == "cc755032984579e20697ed71dbd1f0e4b7a4c62e4d5a8bbe5772a7e0ed281d04"
)
assert (
    hashes["codeprinter"]
    == "41401633a1f8e5806477b7d7ea35d73b78feb5f55a1e1cf16d79fb3a74a6d04b"
)
assert (
    hashes["boolalg"]
    == "1aac4bb6a51a9e01a84a3b2770a0f394b104ee26157b9aac32d3e1ced9e223d7"
)
expression = s.Equivalent(*s.symbols("p q r"))
correct = s.to_nnf(expression)
records = {}
for printer in ["fortran", "fortran-free"]:
    settings = {} if printer == "fortran" else {"source_format": "free", "standard": 95}
    before, after = s.fcode(expression, **settings), s.fcode(correct, **settings)
    assert before != after
    records[repr((s.srepr(expression), printer, []))] = {
        "before": repr(before),
        "after": repr(after),
    }
result = (
    json.dumps(
        {
            "sympy": s.__version__,
            "source_sha256": hashes,
            "correction": "All-equal NNF, not a chain of binary EQV; neither engine nor original test inputs are rewritten",
            "nnf": s.srepr(correct),
            "code": records,
        },
        indent=2,
    )
    + "\n"
)
if args.check:
    assert path.read_text(encoding="utf-8") == result, (
        "Frozen logical reference drifted"
    )
else:
    path.write_text(result, encoding="utf-8", newline="\n")
print(
    "Verified two original n-ary equivalence printer descriptors against reference NNF"
)
