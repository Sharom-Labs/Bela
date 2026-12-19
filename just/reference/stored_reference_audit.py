# /// script
# requires-python = ">=3.12"
# ///
"""Report possible live SymPy calls to review during stored-reference migration."""

import argparse
import ast
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class LiveCalls(ast.NodeVisitor):
    """Calls that may run SymPy. A name imported inside a function counts
    only in that function, and a function passed by name as a stored
    reference's refresh callback is skipped like a lambda callback."""

    def __init__(self, tree):
        self.lines = set()
        self.callbacks = {
            arg.id
            for node in ast.walk(tree)
            if isinstance(node, ast.Call) and is_reference_lookup(node)
            for arg in [
                *node.args[2:3],
                *(kw.value for kw in node.keywords if kw.arg == "compute"),
            ]
            if isinstance(arg, ast.Name)
        }
        self.names = imported(tree)
        self.visit(tree)

    def visit_FunctionDef(self, node):
        if node.name in self.callbacks:
            return
        outer = self.names
        self.names = outer | imported(node)
        self.generic_visit(node)
        self.names = outer

    visit_AsyncFunctionDef = visit_FunctionDef

    def visit_Call(self, node):
        if is_reference_lookup(node):
            # Ignore deferred lambda bodies, not eager calls passed as
            # callbacks (Python would execute those before the lookup).
            for value in [
                *(
                    arg
                    for i, arg in enumerate(node.args)
                    if i != 2 or not isinstance(arg, ast.Lambda)
                ),
                *(
                    kw.value
                    for kw in node.keywords
                    if kw.arg != "compute" or not isinstance(kw.value, ast.Lambda)
                ),
            ]:
                self.visit(value)
            return
        values = [node.func, *node.args, *(kw.value for kw in node.keywords)]
        # Detect both a direct call and patterns like run(sympy, case).
        if any(self.sympy_value(value) for value in values):
            self.lines.add(node.lineno)
        if (
            node.args
            and isinstance(node.args[0], ast.Constant)
            and isinstance(node.args[0].value, str)
        ):
            name = (
                node.func.attr
                if isinstance(node.func, ast.Attribute)
                else getattr(node.func, "id", "")
            )
            if name in {"import_module", "__import__"} and is_sympy(node.args[0].value):
                self.lines.add(node.lineno)
        self.generic_visit(node)

    def sympy_value(self, node):
        while isinstance(node, ast.Attribute):
            node = node.value
        return isinstance(node, ast.Name) and node.id in self.names


def is_sympy(name):
    return name == "sympy" or name.startswith("sympy.")


def is_reference_lookup(node):
    """``stored_sympy_reference(...)`` or ``<store>.expected(...)``."""
    func = node.func
    return (isinstance(func, ast.Name) and func.id == "stored_sympy_reference") or (
        isinstance(func, ast.Attribute) and func.attr == "expected"
    )


def imported(scope):
    """SymPy names imported directly in ``scope``, not in nested functions."""
    names = set()
    stack = list(ast.iter_child_nodes(scope))
    while stack:
        node = stack.pop()
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
            continue
        if isinstance(node, ast.Import):
            names.update(
                alias.asname or alias.name.split(".")[0]
                for alias in node.names
                if is_sympy(alias.name)
            )
        elif isinstance(node, ast.ImportFrom) and is_sympy(node.module or ""):
            names.update(alias.asname or alias.name for alias in node.names)
        stack.extend(ast.iter_child_nodes(node))
    return names


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="*", type=Path, default=[ROOT / "tests/py"])
    args = parser.parse_args()
    files = set()
    for path in args.paths:
        files.update(path.rglob("test_*.py") if path.is_dir() else [path])
    count = 0
    for path in sorted(files):
        text = path.read_text(encoding="utf-8")
        lines = text.splitlines()
        for line in sorted(LiveCalls(ast.parse(text, filename=str(path))).lines):
            print(f"{path}:{line}: {lines[line - 1].strip()}")
            count += 1
    refs = ROOT / "tests/py/references"
    stored = [*refs.glob("*/*.json"), *refs.glob("*/*.json.gz")]
    print(
        f"{count} possible live calls; API checks and calls in deferred helpers need manual review"
    )
    print(
        f"{len(stored)} stored references; {sum(p.stat().st_size for p in stored):,} bytes"
    )


if __name__ == "__main__":
    main()
