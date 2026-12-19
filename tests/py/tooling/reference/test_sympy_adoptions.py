"""Reviewed master expectations cannot silently drop guarded assertions."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast
import doctest
import re
import textwrap
from pkgutil import resolve_name

import pytest
import sympy
from relational_display import normalize_relational_display

from just.reference import sympy_adoptions as adopted


@pytest.mark.parametrize(
    ("reference", "display"),
    [
        ("StrictGreaterThan: f(x) > -oo", "StrictGreaterThan: -oo < f(x)"),
        ("Domain: (x < 2) & (x >= 0)", "Domain: 0 <= x < 2"),
        (
            "relationship did not evaluate: q - 1 >= 0",
            "relationship did not evaluate: 0 <= q - 1",
        ),
        (
            "CodeBlock(\n    While(β > 1, body=CodeBlock(Return(β)))\n)",
            "CodeBlock(\n    While(1 < β, body=CodeBlock(Return(β)))\n)",
        ),
        (
            "Plot object containing:\n[0]: cartesian line: Piecewise((zeta(y), re(y) > 1), (0, True)) for y over (2.0, 10.0)",
            "Plot object containing:\n[0]: cartesian line: Piecewise((zeta(y), 1 < re(y)), (0, True)) for y over (2.0, 10.0)",
        ),
        ("(x >= 0) & (x < 2) & Eq(x, n)", "(0 <= x) & (x < 2) & Eq(x, n)"),
        ("(x > 0) & (x > 1)", "(0 < x) & (1 < x)"),
        ("(x < y) & (y < x)", "(x < y) & (y < x)"),
        (
            "StrictGreaterThan(Symbol('x'), Integer(0))",
            "StrictGreaterThan(Symbol('x'), Integer(0))",
        ),
        ('message("source > result")', 'message("source > result")'),
        (
            "While(Abs(x) > 1, body=CodeBlock(\n    Print(x, format_string=%d)\n))",
            "While(1 < Abs(x), body=CodeBlock(\n    Print(x, format_string=%d)\n))",
        ),
    ],
)
def test_normalize_only_relational_display(reference, display):
    assert normalize_relational_display(reference) == display


def edited_tests(tree, edited):
    """The edited tests in source order: ``name`` for a module-level test,
    ``Class::name`` for a test class's method."""
    for node in tree.body:
        if isinstance(node, ast.FunctionDef) and node.name in edited:
            yield node.name, node
        elif isinstance(node, ast.ClassDef):
            for item in node.body:
                name = f"{node.name}::{getattr(item, 'name', '')}"
                if isinstance(item, ast.FunctionDef) and name in edited:
                    yield name, item


@pytest.mark.parametrize("path", adopted.TEST_EDITS)
def test_reviewed_source_preserves_every_assertion(path):
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    changed = adopted.test_source(path, source)
    edited = adopted.TEST_EDITS[path]
    lines = source.splitlines(keepends=True)
    expected = []
    end = 0
    seen = set()
    for name, before in edited_tests(ast.parse(source), edited):
        assert name not in seen
        seen.add(name)
        # The span includes the decorators (parametrized expectations).
        start = min([d.lineno for d in before.decorator_list] + [before.lineno]) - 1
        expected.extend(lines[end:start])
        end = before.end_lineno
        original = "".join(lines[start:end])
        splices = []
        for old_literal, new_literal, *count in edited[name]:
            # A prior edit may already claim an occurrence of a shorter
            # literal (for example in two similar ODE classifications).
            offsets = [
                hit.start()
                for hit in re.finditer(re.escape(old_literal), original)
                if all(
                    hit.end() <= left or hit.start() >= right
                    for left, right, _ in splices
                )
            ]
            # An edit replaces exactly its declared number of occurrences.
            assert len(offsets) == (count[0] if count else 1)
            splices.extend(
                (offset, offset + len(old_literal), new_literal) for offset in offsets
            )
        # Compare at the reviewed offsets, not by looking for the old text:
        # a replacement can wrap the original expression in a larger one.
        pieces = []
        cursor = 0
        for left, right, replacement in sorted(splices):
            assert cursor <= left
            pieces.extend((original[cursor:left], replacement))
            cursor = right
        pieces.append(original[cursor:])
        segment = "".join(pieces)
        (after,) = ast.parse(textwrap.dedent(segment)).body
        assert isinstance(after, ast.FunctionDef) and after.name == before.name
        # Positions aside, the edit changes the test (body or decorators);
        # every other surrounding byte is verified below.
        assert ast.dump(before) != ast.dump(after)
        old_count = sum(isinstance(n, ast.Assert) for n in ast.walk(before))
        new_count = sum(isinstance(n, ast.Assert) for n in ast.walk(after))
        assert old_count + adopted.ADDED_ASSERTIONS.get((path, name), 0) == new_count
        expected.append(segment)
    assert seen == set(edited)
    expected.extend(lines[end:])
    # An exact splice comparison preserves every unedited assertion,
    # decorator and comment without parsing or walking those nodes twice.
    assert changed == "".join(expected)


@pytest.mark.parametrize("path", adopted.TEST_EDITS)
def test_source_drift_fails_closed(path):
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    literal = next(iter(adopted.TEST_EDITS[path].values()))[0][0]
    with pytest.raises(ValueError, match="Unreviewed upstream expectation drift"):
        adopted.test_source(path, source.replace(literal, "unreviewed"))
    with pytest.raises(ValueError, match="Unreviewed upstream test drift"):
        adopted.test_source(path, "def unrelated():\n    assert True\n")


def test_cannot_drop_an_assertion(monkeypatch):
    monkeypatch.setitem(
        adopted.TEST_EDITS,
        "synthetic.py",
        {"test_example": [("assert 1 == 1", "pass")]},
    )
    with pytest.raises(ValueError, match="Adoption changed assertion count"):
        adopted.test_source("synthetic.py", "def test_example():\n    assert 1 == 1\n")


def test_reviewed_spans_remain_independent_when_an_edit_adds_lines(monkeypatch):
    path = "synthetic.py"
    monkeypatch.setitem(
        adopted.TEST_EDITS,
        path,
        {
            "first": [("assert x == 1", "assert x == (\n        2\n    )")],
            "second": [("assert y == 3", "assert y == 4")],
        },
    )
    source = (
        "@decorated\ndef first():\n    assert x == 1\n\n"
        "# Keep this comment and the decorator below.\n"
        "@decorated\ndef second():\n    assert y == 3\n"
    )
    expected = source.replace(
        "assert x == 1", "assert x == (\n        2\n    )"
    ).replace("assert y == 3", "assert y == 4")
    assert adopted.test_source(path, source) == expected


def test_riccati_factory_changes_only_the_five_reviewed_solution_fields():
    path = "solvers/ode/tests/test_single.py"
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    changed = adopted.test_source(path, source)

    def cases(text):
        factory = next(
            node
            for node in ast.parse(text).body
            if isinstance(node, ast.FunctionDef)
            and node.name == "_get_examples_ode_sol_1st_rational_riccati"
        )
        returned = next(
            node.value for node in factory.body if isinstance(node, ast.Return)
        )
        examples = next(
            value
            for key, value in zip(returned.keys, returned.values)
            if key.value == "examples"
        )
        return {
            key.value: {
                field.value: value for field, value in zip(case.keys, case.values)
            }
            for key, case in zip(examples.keys, examples.values)
        }

    old, new = cases(source), cases(changed)
    assert old.keys() == new.keys()
    edited = set()
    for name, fields in old.items():
        assert fields.keys() == new[name].keys()
        for field, value in fields.items():
            if ast.dump(value) != ast.dump(new[name][field]):
                assert field == "sol"
                edited.add(name)
    assert edited == {f"rational_riccati_{index:02}" for index in range(5, 10)}
    # These five old families were already correct; the fixed solver chooses
    # a different integration-constant origin. They are not five wrong results.
    namespace = {
        **vars(sympy),
        "x": sympy.Symbol("x"),
        "f": sympy.Function("f"),
        "C1": sympy.Symbol("C1"),
    }
    constant = namespace["C1"]
    for index, shift in zip(
        range(5, 10), [1, 1, sympy.Rational(1, 3), 1, 1], strict=True
    ):
        name = f"rational_riccati_{index:02}"
        before = eval(
            compile(ast.Expression(old[name]["sol"]), "old_expected", "eval"), namespace
        )[0]
        after = eval(
            compile(ast.Expression(new[name]["sol"]), "new_expected", "eval"), namespace
        )[0]
        assert (
            sympy.cancel(before.rhs - after.rhs.subs(constant, constant - shift)) == 0
        )


def test_unrelated_source_is_unchanged():
    source = "def test_other():\n    assert 1 == 1\n"
    assert adopted.test_source("other.py", source) == source


@pytest.mark.parametrize("home", adopted.DOCTEST_EDITS)
def test_doctest_changes_only_reviewed_want(home):
    # Homes can name a class property as well as a module-level function.
    text = resolve_name(home).__doc__
    test = doctest.DocTestParser().get_doctest(text, {}, home, "adoption.py", 0)
    edits = {(source, old): new for source, old, new in adopted.DOCTEST_EDITS[home]}
    before = [(e.source, e.want, e.exc_msg, dict(e.options)) for e in test.examples]
    adopted.doctest_expectations(test)
    changed = 0
    for old, example in zip(before, test.examples, strict=True):
        assert (example.source, example.options) == (old[0], old[3])
        if old[1] != example.want:
            changed += 1
            assert example.want == edits[example.source, old[1]]
            # An adopted exception's message is the reviewed WANT's own.
            reparsed = doctest.DocTestParser().get_examples(
                ">>> " + example.source + example.want
            )[0]
            assert example.exc_msg == reparsed.exc_msg
        else:
            assert example.exc_msg == old[2]
    assert changed == len(edits)
    with pytest.raises(ValueError, match="Unreviewed upstream expectation drift"):
        adopted.doctest_expectations(test)


@pytest.mark.parametrize("home", adopted.DOCUMENTATION_EDITS)
def test_documentation_has_exact_reviewed_change(home):
    text = resolve_name(home).__doc__
    updated = adopted.documentation(home, text)
    expected = text
    for before, after, count in adopted.DOCUMENTATION_EDITS[home]:
        assert expected.count(before) == count
        expected = expected.replace(before, after, count)
    assert updated == expected
    with pytest.raises(ValueError, match="Unreviewed upstream expectation drift"):
        adopted.documentation(home, updated)
    assert adopted.documentation("unrelated", text) == text


def test_syntactically_invalid_upstream_source_fails_closed():
    path = next(iter(adopted.TEST_EDITS))
    with pytest.raises(ValueError, match="Unreviewed upstream expectation drift"):
        adopted.test_source(path, "def broken(:\n")


def test_repeated_doctest_command_selects_exact_original_want():
    text = (
        ">>> [gen.order() for gen in ipcgs]\n[2, 2, 2]\n"
        ">>> [gen.order() for gen in ipcgs]\n[3]\n"
    )
    test = doctest.DocTestParser().get_doctest(
        text, {}, adopted.PCGS_HOME, "pcgs.py", 0
    )
    adopted.doctest_expectations(test)
    assert [example.want for example in test.examples] == ["[2, 2, 2]\n", "[3, 3]\n"]
    assert [example.source for example in test.examples] == [adopted.PCGS_SOURCE] * 2


def test_ambiguous_repeated_doctest_wants_fail_closed():
    text = ">>> [gen.order() for gen in ipcgs]\n[3]\n" * 2
    test = doctest.DocTestParser().get_doctest(
        text, {}, adopted.PCGS_HOME, "pcgs.py", 0
    )
    with pytest.raises(ValueError, match="Unreviewed upstream expectation drift"):
        adopted.doctest_expectations(test)
    assert [example.want for example in test.examples] == ["[3]\n", "[3]\n"]


@pytest.mark.parametrize(
    "path,name,assertions,changed_rhs",
    [
        ("assumptions/tests/test_query.py", "test_nonzero", 19, 1),
        ("assumptions/tests/test_query.py", "test_complex", 58, 2),
        ("assumptions/tests/test_satask.py", "test_zero_pow", 4, 1),
        ("assumptions/tests/test_satask.py", "test_abs", 6, 2),
        ("assumptions/tests/test_satask.py", "test_get_relevant_clsfacts", 2, 1),
    ],
)
def test_atomic_assumptions_changes_only_reviewed_expected_rhs(
    path, name, assertions, changed_rhs
):
    # #27492/#29225 plus independently disproved master norm/power claims.
    # Preserve each original call, assumption, wrapper and complete body;
    # only seven comparison RHSs may change across these five functions.
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    changed = adopted.test_source(path, source)

    def function(text):
        return next(
            node
            for node in ast.parse(text).body
            if isinstance(node, ast.FunctionDef) and node.name == name
        )

    old, new = function(source), function(changed)
    old_asserts = [node for node in ast.walk(old) if isinstance(node, ast.Assert)]
    new_asserts = [node for node in ast.walk(new) if isinstance(node, ast.Assert)]
    assert len(old_asserts) == len(new_asserts) == assertions
    differences = {}
    for before, after in zip(old_asserts, new_asserts, strict=True):
        assert isinstance(before.test, ast.Compare)
        assert isinstance(after.test, ast.Compare)
        assert len(before.test.comparators) == len(after.test.comparators) == 1
        assert ast.dump(before.test.left) == ast.dump(after.test.left)
        old_rhs, new_rhs = before.test.comparators[0], after.test.comparators[0]
        if ast.dump(old_rhs) != ast.dump(new_rhs):
            lhs = ast.unparse(before.test.left)
            assert lhs not in differences
            differences[lhs] = (ast.unparse(old_rhs), ast.unparse(new_rhs))
        before.test.comparators = [ast.Constant(value=None)]
        after.test.comparators = [ast.Constant(value=None)]
    assert len(differences) == changed_rhs
    if name == "test_complex":
        assert differences == {
            "ask(Q.complex(Abs(x)))": ("True", "None"),
            "ask(Q.complex(x ** y), Q.complex(x) & Q.complex(y))": ("True", "None"),
        }
    # Includes _both_exp_pow's decorator, not just assertion slices.
    assert ast.dump(old) == ast.dump(new)


def test_atan_adoption_preserves_all_inputs_and_other_assertions():
    path = "functions/elementary/tests/test_trigonometric.py"
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    changed = adopted.test_source(path, source)

    def function(text):
        return next(
            node
            for node in ast.parse(text).body
            if isinstance(node, ast.FunctionDef) and node.name == "test_atan"
        )

    old, new = function(source), function(changed)
    old_asserts = [n for n in ast.walk(old) if isinstance(n, ast.Assert)]
    new_asserts = [n for n in ast.walk(new) if isinstance(n, ast.Assert)]
    assert len(old_asserts) == len(new_asserts)
    differences = 0
    for before, after in zip(old_asserts, new_asserts, strict=True):
        if ast.dump(before) == ast.dump(after):
            continue
        differences += 1
        assert ast.unparse(before.test.left) == "atan(zoo)"
        assert ast.dump(before.test.left) == ast.dump(after.test.left)
        assert ast.unparse(before.test.comparators[0]) == "AccumBounds(-pi / 2, pi / 2)"
        assert ast.unparse(after.test.comparators[0]) == "atan(zoo, evaluate=False)"
        before.test.comparators = [ast.Constant(value=None)]
        after.test.comparators = [ast.Constant(value=None)]
    assert differences == 1
    assert ast.dump(old) == ast.dump(new)


def test_linear_matrix_cancellation_adoption_retains_the_exact_original_call():
    path = "solvers/tests/test_solveset.py"
    source = (Path(sympy.__file__).parent / path).read_text(encoding="utf-8")
    changed = adopted.test_source(path, source)

    def function(text):
        return next(
            n
            for n in ast.parse(text).body
            if isinstance(n, ast.FunctionDef) and n.name == "test_linear_eq_to_matrix"
        )

    before, after = function(source), function(changed)
    replacements = 0
    assert len(before.body) == len(after.body)
    for old, new in zip(before.body, after.body, strict=True):
        if ast.dump(old) == ast.dump(new):
            continue
        replacements += 1
        assert isinstance(old, ast.Expr) and isinstance(old.value, ast.Call)
        assert ast.unparse(old.value.func) == "raises"
        assert ast.unparse(old.value.args[0]) == "ValueError"
        assert isinstance(old.value.args[1], ast.Lambda)
        assert isinstance(new, ast.Assert) and isinstance(new.test, ast.Compare)
        assert ast.dump(old.value.args[1].body) == ast.dump(new.test.left)
        assert ast.unparse(new.test.comparators[0]) == "(Matrix([[0]]), Matrix([[1]]))"
    assert replacements == 1
