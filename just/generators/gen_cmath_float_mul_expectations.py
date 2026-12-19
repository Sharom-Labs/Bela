# /// script
# requires-python = ">=3.11"
# ///
"""Verify or regenerate the exact Cmath rational-formatting reference.

Run with the project's SymPy 1.14 test dependencies. Pass the local copy
of sympy/printing/codeprinter.py from the pinned #30428 revision. Only
SymPy is used to compute the before and after strings.
"""

import argparse
import ast
import hashlib
import json
import os
import re
import runpy
import subprocess
import sys
from importlib import import_module
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "tests/py/printing/data/cmath_float_mul_expectations.json"
FLOAT_UPSTREAM = "4ae9d76a0fb9487d2b65032728be388f6be4b4f1"
MUL_UPSTREAM = "33ba4758383a77c8a49a97f01ba08d7184fb59db"
MUL_SHA256 = "6b6c760d4794b89075314caabdac4d3a3ae3e5801c7ba2caf17b2674d415b24b"


def corrected_mul(path):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != MUL_SHA256:
        raise ValueError(f"Unreviewed upstream source: {path}")
    cls = next(
        n
        for n in ast.parse(data).body
        if isinstance(n, ast.ClassDef) and n.name == "CodePrinter"
    )
    method = next(
        n for n in cls.body if isinstance(n, ast.FunctionDef) and n.name == "_print_Mul"
    )
    original = import_module("sympy.printing.codeprinter").CodePrinter._print_Mul
    namespace = dict(original.__globals__)
    exec(  # noqa: S102 - upstream source hash checked above
        compile(ast.Module(body=[method], type_ignores=[]), str(path), "exec"),
        namespace,
    )
    return namespace["_print_Mul"]


def normalize(code):
    return re.sub(r"_-?\d{10,}", "_<dummy>", code)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    if os.environ.get("PYTHONHASHSEED") != "0":
        raise SystemExit(
            subprocess.call(
                [sys.executable, *sys.argv], env={**os.environ, "PYTHONHASHSEED": "0"}
            )
        )

    sys.path.insert(0, str(ROOT / "tests/py/support"))
    test = runpy.run_path(str(ROOT / "tests/py/utilities/test_lambdify.py"))
    sympy = test["sympy"]
    if sympy.__version__ != "1.14.0":
        raise SystemExit(f"Expected SymPy 1.14.0, got {sympy.__version__}")
    mul = corrected_mul(args.upstream)
    oracle = type(
        "CmathPrinter", (test["CmathFloatLiteralOracle"],), {"_print_Mul": mul}
    )
    records = {}
    for prog in test["fuzz_cases"](21, 300, constants=True, floats=True):
        expr = test["build"](prog, sympy)
        if not test["cmath_float_cycle"](test["fuzz_printed"](sympy, expr, "cmath")):
            continue
        old = test["cmath_literal_output"](expr, "cmath")
        if not isinstance(old, str):
            continue
        before, after = normalize(old), normalize(oracle().doprint(expr))
        if before != after:
            records[repr(("fuzz", prog, "cmath"))] = {"before": before, "after": after}

    payload = {
        "float_upstream": FLOAT_UPSTREAM,
        "mul_upstream": MUL_UPSTREAM,
        "mul_sha256": MUL_SHA256,
        "cases": records,
    }
    result = json.dumps(payload, indent=2) + "\n"
    if args.check:
        if args.output.read_text(encoding="utf-8") != result:
            raise SystemExit("Frozen reference table differs")
    else:
        args.output.write_text(result, encoding="utf-8")
    print(f"Verified {len(records)} Cmath reference replacements")


if __name__ == "__main__":
    main()
