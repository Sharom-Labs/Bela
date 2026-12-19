# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Freeze two reviewed Fortran fold-precedence descriptors, reference-only.

Uses full unmodified 1.14 and pinned-master engines. Never imports bela or
patches reference methods. Other master coercion/grouping changes are excluded.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))



import argparse
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--master-python", type=Path, required=True)
parser.add_argument("--check", action="store_true")
parser.add_argument(
    "--output",
    type=Path,
    default=ROOT / "tests/py/printing/data/fortran_fold_master_expectations.json",
)
args = parser.parse_args()
program = """
import hashlib, json, random, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import sympy as s
import sympy.printing.fortran as fortran
import sympy.printing.codeprinter as codeprinter
from sympy_exact import build, program
cases = []
for seed, count, index, settings in [
    (31, 150, 131, dict(constants=True, floats=True)),
    (33, 100, 95, dict(minmax=True, assumptions=True)),
]:
    rng = random.Random(seed)
    descriptors = [program(rng, 4, **settings) for _ in range(count)]
    descriptor = descriptors[index]
    expression = build(descriptor, s)
    for printer in ['fortran', 'fortran-free']:
        options = {} if printer == 'fortran' else dict(source_format='free', standard=95)
        cases.append(dict(descriptor=repr(descriptor), expression=s.srepr(expression),
            printer=printer, code=s.fcode(expression, **options)))
print(json.dumps(dict(cases=cases,
    source_sha256=hashlib.sha256(Path(fortran.__file__).read_bytes()).hexdigest(),
    codeprinter_sha256=hashlib.sha256(Path(codeprinter.__file__).read_bytes()).hexdigest())))
"""


def reference(interpreter):
    result = subprocess.run(
        [str(interpreter), "-c", program, str(ROOT / "tests/py/support")],
        check=True,
        capture_output=True,
        text=True,
        timeout=60,
        env={**os.environ, "PYTHONHASHSEED": "0"},
        encoding="utf-8",
    )
    return json.loads(result.stdout)


old = reference(sys.executable)
master = reference(args.master_python)
assert (
    old["source_sha256"]
    == "cc755032984579e20697ed71dbd1f0e4b7a4c62e4d5a8bbe5772a7e0ed281d04"
)
assert (
    master["source_sha256"]
    == "97bb8b04427aaf63c1b27daf7b0f530a56ad4a1b7818ce38077d12776b1f6672"
)
assert (
    old["codeprinter_sha256"]
    == "41401633a1f8e5806477b7d7ea35d73b78feb5f55a1e1cf16d79fb3a74a6d04b"
)
assert (
    master["codeprinter_sha256"]
    == "6b6c760d4794b89075314caabdac4d3a3ae3e5801c7ba2caf17b2674d415b24b"
)
records = {}
for before, after in zip(old["cases"], master["cases"], strict=True):
    assert before["descriptor"] == after["descriptor"]
    assert before["printer"] == after["printer"]
    assert before["code"] != after["code"]
    key = repr((before["expression"], before["printer"], []))
    records[key] = {"before": repr(before["code"]), "after": repr(after["code"])}
assert len(records) == 4
payload = {
    "upstream": "33ba4758383a77c8a49a97f01ba08d7184fb59db",
    "source": "sympy/printing/fortran.py",
    "old_source_sha256": old["source_sha256"],
    "master_source_sha256": master["source_sha256"],
    "old_codeprinter_sha256": old["codeprinter_sha256"],
    "master_codeprinter_sha256": master["codeprinter_sha256"],
    "generator": "just/generators/gen_fortran_fold_expectations.py",
    "scope": "Only the two reviewed original negative folded-function descriptors, each in fixed/free form; no Mod type coercion or redundant cmplx grouping adoption",
    "descriptors": [case["descriptor"] for case in old["cases"][::2]],
    "code": records,
}
content = json.dumps(payload, indent=2) + "\n"
if args.check:
    assert args.output.read_text(encoding="utf-8") == content, (
        "Frozen Fortran reference expectations drifted"
    )
else:
    args.output.write_text(content, encoding="utf-8", newline="\n")
print(f"{len(records)} literal Fortran replacements from two original descriptors")
