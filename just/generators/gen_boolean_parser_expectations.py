# /// script
# requires-python = ">=3.12"
# ///
"""Freeze two already adopted Boolean parser corrections from pure references.

Run under `just slots -n 1 -- uv run ...`. Both reference interpreters run the
entire unchanged SYMPIFY_OPTION_CASES corpus. No bela module is imported and
no reference method is replaced. Only two reviewed results are adopted.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import ast
import hashlib
import json
import os
import subprocess

ROOT = Path(__file__).resolve().parents[2]
MASTER_HASHES = {
    "core/operations.py": "181a1bd146e5472ad2a1bc473aa088f02eb7ee7c317ba19fa5b24f2444be203c",
    "core/sympify.py": "a340f3bc6bae0504417a2cc6b8e2097d8aad0dc3141b75eda986f4ab457fc648",
    "logic/boolalg.py": "673f9c57eacab5efe04acb92bad86c747ab1a05e039e1f92198ce351f60abae0",
    "parsing/sympy_parser.py": "b1cbc041b034cec67d94ace174710c3d67ef697e249b2ec4152d5bd514600064",
}
WORKER = r"""
import ast, hashlib, json, sys
from pathlib import Path
import sympy
assert not any(name == 'sympy_bela' or name.startswith('sympy_bela.') for name in sys.modules)
request = json.load(sys.stdin)
source = Path(request['source'])
text = source.read_text()
tree = ast.parse(text)
assignment = next(n for n in tree.body if isinstance(n, ast.Assign) and any(isinstance(t, ast.Name) and t.id == 'SYMPIFY_OPTION_CASES' for t in n.targets))
cases = ast.literal_eval(assignment.value)
functions = [n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name in ('_result', '_srepr')]
assert len(functions) == 2
namespace = {'sympy': sympy}
exec(compile(ast.Module(body=functions, type_ignores=[]), str(source), 'exec'), namespace)
values = [namespace['_result'](lambda: sympy.sympify(text, **options)) for text, options in cases]
root = Path(sympy.__file__).parent
hashes = {p: hashlib.sha256((root/p).read_bytes()).hexdigest() for p in request['files']}
assert not any(name == 'sympy_bela' or name.startswith('sympy_bela.') for name in sys.modules)
print(json.dumps({'version': sympy.__version__, 'hashes': hashes, 'cases': cases, 'values': values}))
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--master-python", type=Path, required=True)
    parser.add_argument(
        "--reference-python",
        type=Path,
        default=ROOT
        / ".venv"
        / ("Scripts/python.exe" if os.name == "nt" else "bin/python"),
    )
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    source = ROOT / "tests/py/parsing/test_parsing.py"
    request = json.dumps({"source": str(source), "files": list(MASTER_HASHES)})
    records = []
    for python in (args.reference_python, args.master_python):
        result = subprocess.run(
            [str(python), "-c", WORKER],
            input=request,
            text=True,
            capture_output=True,
            check=True,
            env={**os.environ, "PYTHONHASHSEED": "0"},
            cwd=ROOT,
            encoding="utf-8",
        )
        records.append(json.loads(result.stdout))
    old, master = records
    assert old["version"] == "1.14.0"
    assert master["hashes"] == MASTER_HASHES, "Pinned master source drift"
    assert old["cases"] == master["cases"]
    adopted = {"1 < 2 <= 3 < 4", "True | False"}
    rows = []
    for (text, options), before, after in zip(
        old["cases"], old["values"], master["values"], strict=True
    ):
        if text in adopted and options == {"evaluate": False}:
            assert before != after
            rows.append(
                {
                    "input": text,
                    "options": options,
                    "reference": before,
                    "master": after,
                }
            )
    assert len(rows) == 2
    tree = ast.parse(source.read_text(encoding="utf-8"))
    assignment = next(
        n
        for n in tree.body
        if isinstance(n, ast.Assign)
        and any(
            isinstance(t, ast.Name) and t.id == "SYMPIFY_OPTION_CASES"
            for t in n.targets
        )
    )
    descriptor = ast.get_source_segment(source.read_text(encoding="utf-8"), assignment)
    payload = {
        "upstream": "33ba4758383a77c8a49a97f01ba08d7184fb59db",
        "method": "Unmodified full sympify calls in isolated pure-reference interpreters; original complete option corpus and result-formatting functions",
        "descriptor_sha256": hashlib.sha256(descriptor.encode()).hexdigest(),
        "descriptor_count": len(old["cases"]),
        "reference_version": old["version"],
        "master_version": master["version"],
        "master_source_sha256": MASTER_HASHES,
        "cases": rows,
    }
    output = ROOT / "tests/py/parsing/data/boolean_parser_expectations.json"
    encoded = json.dumps(payload, indent=2) + "\n"
    if args.check:
        assert output.read_text(encoding="utf-8") == encoded, (
            "Frozen Boolean parser data drift"
        )
    else:
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(encoded, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
