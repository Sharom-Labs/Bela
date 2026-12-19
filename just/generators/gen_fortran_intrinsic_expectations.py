# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Freeze corrected legacy FunctionCall ASTs from pure 1.14 constructors.

Runs both complete original descriptors unchanged, first with genuine 1.14
helpers, then with local corrected helper constructors. No SymPy module is
patched and no bela code is imported. Compiled value certificates, not this
metadata table, establish the Fortran semantic correction.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))



import argparse
import ast
import hashlib
import inspect
import json

import sympy
from sympy.codegen import fnodes
from sympy.codegen.ast import FunctionCall, String, none
from sympy.codegen.fnodes import ArrayConstructor

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/py/support"))
from codegen_cases import show
from module_namespace import public

SOURCES = [
    "allocated('x'), lbound('arr', dim=2), ubound('a', 0), shape('x'), size(x, 1, 4)",
    "reshape('a', 'b', 1, 2), reshape('a', 'b', None, 2)",
]


def absent(value):
    return value is None or value == none


def printable(value):
    if absent(value):
        return none
    if isinstance(value, str):
        return String(value)
    if isinstance(value, (list, tuple, sympy.Tuple)):
        return ArrayConstructor(sympy.sympify(value))
    return sympy.sympify(value)


def corrected(name, required, optional):
    optional = list(optional)
    while optional and absent(optional[-1]):
        optional.pop()
    return FunctionCall(name, [printable(v) for v in (*required, *optional)])


def helpers():
    return {
        "allocated": lambda array: corrected("allocated", (array,), ()),
        "lbound": lambda array, dim=None, kind=None: corrected(
            "lbound", (array,), (dim, kind)
        ),
        "ubound": lambda array, dim=None, kind=None: corrected(
            "ubound", (array,), (dim, kind)
        ),
        "size": lambda array, dim=None, kind=None: corrected(
            "size", (array,), (dim, kind)
        ),
        "shape": lambda source, kind=None: corrected("shape", (source,), (kind,)),
        "reshape": lambda source, shape, pad=None, order=None: corrected(
            "reshape", (source, shape), (pad, order)
        ),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    assert sympy.__version__ == "1.14.0"
    source = ROOT / "tests/py/codegen/test_codegen_ast.py"
    text = source.read_text(encoding="utf-8")
    tree = ast.parse(text)
    assignments = {
        n.targets[0].id: n
        for n in tree.body
        if isinstance(n, ast.Assign) and isinstance(n.targets[0], ast.Name)
    }
    prelude = ast.literal_eval(assignments["PRELUDE"].value)
    # The original corpus contains a constant conditional expression.
    cases = eval(
        compile(ast.Expression(assignments["CASES"].value), str(source), "eval")
    )
    rows = []
    for expression in SOURCES:
        assert cases.count(expression) == 1
        values = []
        for repair in (False, True):
            namespace = public(sympy)
            exec(prelude.format(M="sympy"), namespace)  # noqa: S102 - original local test prelude
            if repair:
                namespace.update(helpers())
            values.append(show(sympy, eval(expression, namespace)))
        before, after = values
        assert before != after
        rows.append(
            {
                "key": ["codegen-ast", expression],
                "reference": before,
                "corrected": after,
            }
        )
    assert not any(n == "sympy_bela" or n.startswith("sympy_bela.") for n in sys.modules)
    payload = {
        "reference_version": sympy.__version__,
        "method": "Complete original descriptors, unmodified 1.14 then local corrected legacy FunctionCall constructors; never bela values or module patches",
        "descriptor_corpus_sha256": hashlib.sha256(
            ast.get_source_segment(text, assignments["CASES"]).encode()
        ).hexdigest(),
        "prelude_sha256": hashlib.sha256(prelude.encode()).hexdigest(),
        "reference_fnodes_sha256": hashlib.sha256(
            Path(inspect.getfile(fnodes)).read_bytes()
        ).hexdigest(),
        "cases": rows,
    }
    output = ROOT / "tests/py/codegen/data/fortran_intrinsic_expectations.json"
    encoded = json.dumps(payload, indent=2) + "\n"
    if args.check:
        assert output.read_text(encoding="utf-8") == encoded, "Frozen Fortran intrinsic AST data drift"
    else:
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(encoded, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
