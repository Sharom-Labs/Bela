# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Source census for lane B's object-model audit (not a coverage claim).

Run under the project interpreter and CPU slots:
    just slots -n 1 -- uv run python just/native/b9_object_audit.py

Rows include private classes. Basic classes with no detected state writes are
retained in the JSON census: absence of an AST assignment is not proof that
inherited methods or helper calls do not mutate their state.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import ast
import importlib
import inspect
import json

import sympy

AREAS = ("physics/quantum", "physics/secondquant.py", "stats", "tensor", "liealgebras")
ROOT = Path(__file__).resolve().parents[2]


def census():
    base = Path(sympy.__file__).parent
    rows = []
    for area in AREAS:
        path = base / area
        files = [path] if path.is_file() else sorted(path.rglob("*.py"))
        for file in files:
            if "tests" in file.parts:
                continue
            module_name = "sympy." + ".".join(
                file.relative_to(base).with_suffix("").parts
            )
            classes = [
                n
                for n in ast.parse(file.read_text(encoding="utf-8")).body
                if isinstance(n, ast.ClassDef)
            ]
            if not classes:
                continue
            module = importlib.import_module(module_name)
            for node in classes:
                cls = getattr(module, node.name, None)
                if not inspect.isclass(cls):
                    continue
                methods = [n for n in node.body if isinstance(n, ast.FunctionDef)]
                writes = sorted(
                    {
                        f"{n.value.id}.{n.attr}"
                        for n in ast.walk(node)
                        if isinstance(n, ast.Attribute)
                        and isinstance(n.ctx, ast.Store)
                        and isinstance(n.value, ast.Name)
                        and n.value.id != "cls"
                    }
                )
                constructor = inspect.getattr_static(cls, "__new__", None)
                if isinstance(constructor, staticmethod):
                    constructor = constructor.__func__
                rows.append(
                    {
                        "class": f"{module_name}.{node.name}",
                        "source": str(file.relative_to(base)),
                        "line": node.lineno,
                        "basic": issubclass(cls, sympy.Basic),
                        "builtin_subclass": next(
                            (
                                b.__name__
                                for b in (dict, list, set, frozenset)
                                if issubclass(cls, b)
                            ),
                            None,
                        ),
                        "slots": [
                            [b.__name__, repr(vars(b)["__slots__"])]
                            for b in cls.__mro__
                            if "__slots__" in vars(b)
                        ],
                        "constructor": getattr(
                            constructor, "__qualname__", repr(constructor)
                        ),
                        "state_writes": writes,
                        "methods": [n.name for n in methods],
                        "public_method_count": sum(
                            not n.name.startswith("_") for n in methods
                        ),
                    }
                )
    return sorted(rows, key=lambda r: (-r["public_method_count"], r["class"]))


def main():
    rows = census()
    target = ROOT / "target" / "b9-object-audit.json"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")
    candidates = [r for r in rows if not r["basic"] or r["state_writes"]]
    print(f"{len(rows)} classes; {len(candidates)} non-Basic/state-write candidates")
    print(
        "AST candidates only; inherited state, source helpers and gates still require review."
    )
    for row in candidates:
        print(
            row["public_method_count"],
            row["class"],
            ",".join(row["state_writes"]),
            sep="\t",
        )
    print(target)


if __name__ == "__main__":
    main()
