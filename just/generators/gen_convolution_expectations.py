# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
"""Freeze 1.14 versus full pinned-master convolution results, reference-only.

No bela module is imported or evaluated. The original seeded descriptors are
compiled from their unchanged generator AST. Normal tests only load literals.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))



import argparse
import ast
import json
import os
import random
import subprocess

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--master-python", type=Path, required=True)
parser.add_argument("--check", action="store_true")
parser.add_argument(
    "--output",
    type=Path,
    default=ROOT / "tests/py/discrete/convolution_master_adoptions.json",
)
args = parser.parse_args()
source = ROOT / "tests/py/discrete/test_discrete.py"
nodes = []
for node in ast.parse(source.read_text(encoding="utf-8")).body:
    if isinstance(node, ast.FunctionDef) and node.name in {"gen", "cases"}:
        nodes.append(node)
    if isinstance(node, ast.Assign) and any(
        isinstance(target, ast.Name) and target.id in {"FUNCS", "PRIME", "CASES"}
        for target in node.targets
    ):
        nodes.append(node)
namespace = {"random": random}
exec(  # noqa: S102 - only the committed descriptor generator, never bela results
    compile(ast.Module(body=nodes, type_ignores=[]), str(source), "exec"), namespace
)


def rational_descriptor(src):
    expression = ast.parse(src, mode="eval").body
    return (
        isinstance(expression, ast.Call)
        and isinstance(expression.func, ast.Name)
        and expression.func.id == "convolution"
        and all(keyword.arg == "cycle" for keyword in expression.keywords)
        and all(
            node.id in {"convolution", "Rational"}
            for node in ast.walk(expression)
            if isinstance(node, ast.Name)
        )
    )


cases = [src for src in namespace["CASES"] if rational_descriptor(src)]
program = """
import hashlib, json, sys
from pathlib import Path
import sympy as M
import sympy.discrete.convolutions as convolutions
ns = {}
exec('from sympy import *', ns)
ns.update(vars(convolutions))
ns.update(x=M.Symbol('x'), y=M.Symbol('y'))
results = {}
for src in json.loads(sys.argv[1]):
    try:
        result = eval(src, ns)
        value = ([v if isinstance(v, int) else M.srepr(v) for v in result]
                 if isinstance(result, list) else M.srepr(result))
    except Exception as error:
        value = f'ERR {type(error).__name__}: {error}'
    results[src] = value
print(json.dumps({'version': M.__version__, 'results': results,
    'source_sha256': hashlib.sha256(Path(convolutions.__file__).read_bytes()).hexdigest()}))
"""


def reference(interpreter):
    result = subprocess.run(
        [str(interpreter), "-c", program, json.dumps(cases)],
        check=True,
        capture_output=True,
        text=True,
        timeout=120,
        env={**os.environ, "PYTHONHASHSEED": "0"},
        encoding="utf-8",
    )
    return json.loads(result.stdout)


old = reference(sys.executable)
master = reference(args.master_python)
assert old["version"] == "1.14.0"
assert (
    old["source_sha256"]
    == "f4bd9dd91ae7ea3a867d5da5071095e8b99c4cd05952e388a8ffdfb8c2333f39"
)
assert (
    master["source_sha256"]
    == "7ef86f851fbe8ac082ee7221f2ce9f1c21c8dfb7d69f43721303b9fb1f6aeee2"
)
adoptions = {
    src: {"old": old["results"][src], "expected": master["results"][src]}
    for src in cases
    if old["results"][src] != master["results"][src]
}
assert len(adoptions) == 5, (
    "Review changed reference cases before refreshing: "
    + json.dumps(
        {
            src: {key: repr(value)[:250] for key, value in row.items()}
            for src, row in adoptions.items()
        },
        indent=2,
    )
)
payload = {
    "provenance": {
        "pin": "33ba4758383a77c8a49a97f01ba08d7184fb59db",
        "source": "sympy/discrete/convolutions.py",
        "old_source_sha256": old["source_sha256"],
        "master_source_sha256": master["source_sha256"],
        "generator": "just/generators/gen_convolution_expectations.py",
    },
    "adoptions": adoptions,
}
content = json.dumps(payload, indent=2) + "\n"
if args.check:
    assert args.output.read_text(encoding="utf-8") == content, "Frozen reference expectations drifted"
else:
    args.output.write_text(content, encoding="utf-8", newline="\n")
print(
    f"{len(cases)} original convolution descriptors; {len(adoptions)} reviewed differences"
)
