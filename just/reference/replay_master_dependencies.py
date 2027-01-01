# /// script
# requires-python = ">=3.12"
# ///
"""Diagnostic dependency-sliced original master functions, not full modules.
No fabricated globals, assertion edits, missing-API proxies, or result adoptions.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import ast
import copy
import hashlib
import json
import os
import random
import subprocess
import time
import traceback

ROOT = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument(
    "--upstream", type=Path, required=True, help="Pinned SymPy package source directory"
)
parser.add_argument(
    "--output", type=Path, help="New JSONL evidence path (never overwritten)"
)
parser.add_argument(
    "--inventory",
    type=Path,
    help="Local diagnostic inventory JSON containing the blocked cases",
)
parser.add_argument("--case", help=argparse.SUPPRESS)
options = parser.parse_args()
PIN = options.upstream.resolve()
OUT = options.output
if not options.case:
    import slots

    if OUT is None or options.inventory is None:
        parser.error("--output and --inventory are required")
    python = (
        ROOT / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
    )
    assert not OUT.exists(), "Do not overwrite evidence"
    with slots.allot(1, "master dependency replay") as units:
        env = slots.environment(
            units, dict(os.environ, PYTHONHASHSEED="0", PYTHONDONTWRITEBYTECODE="1")
        )
        for row in json.loads(options.inventory.read_text(encoding="utf-8"))["blocked"]:
            identifier = row["id"]
            try:
                result = subprocess.run(
                    [
                        str(python),
                        __file__,
                        "--upstream",
                        str(PIN),
                        "--case",
                        identifier,
                    ],
                    check=False,
                    capture_output=True,
                    text=True,
                    timeout=35,
                    env=env,
                    cwd=ROOT,
                    encoding="utf-8",
                )
                if result.returncode:
                    data = {
                        "id": identifier,
                        "status": "process_failure",
                        "stderr": result.stderr[-3000:],
                    }
                else:
                    data = json.loads(result.stdout.splitlines()[-1])
            except subprocess.TimeoutExpired:
                data = {"id": identifier, "status": "timeout", "budget_seconds": 35}
            with OUT.open("a") as stream:
                stream.write(json.dumps(data) + "\n")
            print(identifier, data["status"], data.get("error", ""), flush=True)
    raise SystemExit

identifier = options.case
relative, name = identifier.split("::")
source = PIN / relative
text = source.read_text(encoding="utf-8")
tree = ast.parse(text, str(source))


def defines(node):
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
        return {node.name}
    if isinstance(node, (ast.Import, ast.ImportFrom)):
        return {
            a.asname
            or (a.name.split(".")[0] if isinstance(node, ast.Import) else a.name)
            for a in node.names
        }
    if isinstance(node, (ast.Assign, ast.AnnAssign)):
        targets = node.targets if isinstance(node, ast.Assign) else [node.target]
        return {
            n.id
            for target in targets
            for n in ast.walk(target)
            if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)
        }
    return set()


needed = {name}
selected = set()
while True:
    old = set(needed)
    for index, node in enumerate(tree.body):
        if (
            defines(node) & needed
            or isinstance(node, ast.ImportFrom)
            and any(a.name == "*" for a in node.names)
        ):
            selected.add(index)
            if not isinstance(node, (ast.Import, ast.ImportFrom)):
                needed.update(
                    n.id
                    for n in ast.walk(node)
                    if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Load)
                )
    if needed == old:
        break
body = []
for index, node in enumerate(tree.body):
    if index not in selected and not (
        isinstance(node, ast.ImportFrom) and node.module == "__future__"
    ):
        continue
    if isinstance(node, (ast.Import, ast.ImportFrom)):
        node.names = [
            alias
            for alias in node.names
            if alias.name == "*"
            or (
                alias.asname
                or (
                    alias.name.split(".")[0]
                    if isinstance(node, ast.Import)
                    else alias.name
                )
            )
            in needed
        ]
        if not node.names:
            continue
    body.append(node)
function = next(n for n in body if isinstance(n, ast.FunctionDef) and n.name == name)
original_body = ast.dump(function, include_attributes=True)
original_imports = {
    (n.lineno, n.col_offset): copy.deepcopy(n)
    for n in ast.walk(function)
    if isinstance(n, (ast.Import, ast.ImportFrom))
}
original_function_source = ast.get_source_segment(text, function)
for node in ast.walk(ast.Module(body=body, type_ignores=[])):
    if (
        isinstance(node, ast.ImportFrom)
        and node.module
        and (node.module == "sympy" or node.module.startswith("sympy."))
        and not node.module.startswith("sympy.testing")
    ):
        node.module = "sympy_bela.sympy" + node.module[5:]
    elif isinstance(node, ast.Import):
        for alias in node.names:
            if alias.name == "sympy" or alias.name.startswith("sympy."):
                if alias.asname is None:
                    alias.asname = alias.name.split(".")[0]
                alias.name = "sympy_bela.sympy" + alias.name[5:]
# Import transport can occur inside test bodies; assert test AST equality after
# restoring only those module roots, never changing assertion expressions.
restored = ast.parse(original_function_source)
actual_asserts = [
    ast.dump(n.test) for n in ast.walk(function) if isinstance(n, ast.Assert)
]
original_asserts = [
    ast.dump(n.test) for n in ast.walk(restored) if isinstance(n, ast.Assert)
]
assert actual_asserts == original_asserts


class RestoreImports(ast.NodeTransformer):
    def visit_Import(self, node):
        return original_imports[node.lineno, node.col_offset]

    visit_ImportFrom = visit_Import


assert (
    ast.dump(RestoreImports().visit(copy.deepcopy(function)), include_attributes=True)
    == original_body
)
namespace = {
    "__file__": str(source),
    "__name__": "dependency_sliced_master_diagnostic",
    "__package__": ".".join(("sympy_bela.sympy", *Path(relative).parent.parts)),
}
row = {
    "id": identifier,
    "mode": "original_function_dependency_slice",
    "source_sha256": hashlib.sha256(text.encode()).hexdigest(),
    "function_sha256": hashlib.sha256(original_function_source.encode()).hexdigest(),
    "static_asserts": len(actual_asserts),
    "original_function_ast_verified_except_import_roots": True,
    "selected_top_level_statements": len(body),
    "excluded_top_level_statements": len(tree.body) - len(body),
}
start = time.monotonic()
try:
    import sympy_bela._sympy_bela as extension

    row["extension_sha256"] = hashlib.sha256(
        Path(extension.__file__).read_bytes()
    ).hexdigest()
    import sympy.testing.pytest as helpers

    sys.path.insert(0, str(ROOT / "bench"))
    from sympy_suite import (
        accept_bela_deprecations,
        accept_raises_arguments,
        param_cases,
    )

    accept_raises_arguments(helpers)
    accept_bela_deprecations(helpers)
    # Execute trusted pinned upstream test code, just as the upstream guard does.
    exec(  # noqa: S102
        compile(
            ast.fix_missing_locations(ast.Module(body=body, type_ignores=[])),
            str(source),
            "exec",
        ),
        namespace,
    )
except BaseException as error:  # noqa: BLE001 - record pytest skip/xfail too
    row.update(
        status="dependency_blocked",
        error=f"{type(error).__name__}: {error}",
        traceback=traceback.format_exc(),
    )
else:
    try:
        random.seed(0)
        function = namespace[name]
        cases = param_cases(function)
        if cases is None:
            function()
        else:
            for case in cases:
                function(**case["args"])
            row["parameter_cases"] = len(cases)
            assert cases, "No parameter cases"
        row["status"] = "pass"
    except BaseException as error:  # noqa: BLE001 - record pytest skip/xfail too
        row.update(
            status="fail",
            error=f"{type(error).__name__}: {error}",
            traceback=traceback.format_exc(),
        )
row["seconds"] = time.monotonic() - start
print(json.dumps(row))
