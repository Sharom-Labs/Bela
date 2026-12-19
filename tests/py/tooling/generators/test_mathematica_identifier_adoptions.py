"""Only the reviewed Unicode, unary-Plus, postfix-apply and slot WANTs change."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import pytest
import sympy

from just.reference import sympy_adoptions as adoption

PATH = "parsing/tests/test_mathematica.py"
WANTS = [
    ('chain("+x")', '"x"', '["Plus", "x"]'),
    ('chain("+Sin[x]")', '["Sin", "x"]', '["Plus", ["Sin", "x"]]'),
    ('chain("(+x)")', '"x"', '["Plus", "x"]'),
    ('chain("a//b")', '["a", "b"]', '["b", "a"]'),
    ('chain("a//b//c")', '[["a", "b"], "c"]', '["c", ["b", "a"]]'),
    ('chain("a//b//c//d")', '[[["a", "b"], "c"], "d"]', '["d", ["c", ["b", "a"]]]'),
    ('chain("#n")', '["Slot", "n"]', '["Slot", ["_Str", "n"]]'),
    ('chain("##a")', '["SlotSequence", "a"]', '["Times", ["SlotSequence", "1"], "a"]'),
]


def expr(source):
    return ast.parse(source, mode="eval").body


def test_guard_adoption_preserves_calls_assertions_and_input_dictionary_keys():
    source = (Path(sympy.__file__).parent / PATH).read_text(encoding="utf-8")
    changed = adoption.test_source(PATH, source)
    old, new = ast.parse(source), ast.parse(changed)
    assert [ast.dump(n) for n in ast.walk(old) if isinstance(n, ast.Call)] == [
        ast.dump(n) for n in ast.walk(new) if isinstance(n, ast.Call)
    ]
    # Undo only the nine declared WANT changes, then require the entire AST
    # to be identical. This checks inputs, all other assertions and test bodies.
    for call, before, after in WANTS:
        matches = [
            n
            for n in ast.walk(new)
            if isinstance(n, ast.Compare) and ast.dump(n.left) == ast.dump(expr(call))
        ]
        assert len(matches) == 1
        node = matches[0]
        assert len(node.comparators) == 1
        assert ast.dump(node.comparators[0]) == ast.dump(expr(after))
        node.comparators[0] = expr(before)
    matches = [
        n for n in ast.walk(new) if isinstance(n, ast.Constant) and n.value == "Cos*π/2"
    ]
    assert len(matches) == 1
    matches[0].value = "Cos(π/2)"
    assert ast.dump(old) == ast.dump(new)
    for broken in [
        source.replace("'Cos(π/2)'", "'changed'"),
        source.replace("'Cos(1/2 * π)'", "'changed input'"),
        source.replace('chain("+x")', 'chain("changed")'),
        source.replace('chain("a//b")', 'chain("changed")'),
        source.replace('chain("#n")', 'chain("changed")'),
    ]:
        with pytest.raises(ValueError, match="Unreviewed upstream expectation drift"):
            adoption.test_source(PATH, broken)
