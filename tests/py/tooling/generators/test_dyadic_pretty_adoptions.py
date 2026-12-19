"""#28736 only changes two expected layout literals, never guarded calls."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import sympy

from just.reference import sympy_adoptions as adoption


def test_dyadic_guard_keeps_all_calls_and_comparison_operands():
    path = "physics/vector/tests/test_printing.py"
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    changed = adoption.test_source(path, source)
    old, new = ast.parse(source), ast.parse(changed)
    for kind in (ast.Call, ast.Assert):
        assert [ast.dump(n) for n in ast.walk(old) if isinstance(n, kind)] == [
            ast.dump(n) for n in ast.walk(new) if isinstance(n, kind)
        ]
    old_values = [n.value for n in ast.walk(old) if isinstance(n, ast.Constant)]
    new_values = [n.value for n in ast.walk(new) if isinstance(n, ast.Constant)]
    differences = [
        (a, b) for a, b in zip(old_values, new_values, strict=True) if a != b
    ]
    assert len(differences) == 2
    for before, after in differences:
        assert len(before.splitlines()) == len(after.splitlines()) == 2
        assert before.splitlines()[1] == after.splitlines()[1]
        assert before.splitlines()[0] == after.splitlines()[0].rstrip()
        assert len(set(map(len, after.splitlines()))) == 1
