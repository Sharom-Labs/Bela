"""Boolean evaluation opt-out must preserve the exact supplied argument list."""

import itertools

import pytest
import sympy_bela.sympy as s

CASES = [
    (),
    ("x",),
    ("x", "x"),
    ("x", "y"),
    ("y", "x"),
    ("x", "x", "x"),
    (True, False),
    (2,),
]


def arguments(case):
    x, y = s.symbols("x y")
    return tuple(
        {"x": x, "y": y}[a] if isinstance(a, str) else s.sympify(a) for a in case
    )


@pytest.mark.parametrize("name", ["And", "Or", "Xor", "Equivalent"])
@pytest.mark.parametrize("case", CASES)
def test_explicit_false_retains_type_order_multiplicity_and_constants(name, case):
    constructor = getattr(s, name)
    args = arguments(case)
    result = constructor(*args, evaluate=False)
    assert isinstance(result, constructor)
    assert result.args == args
    if not args:
        assert s.srepr(result) == f"{name}()"
        assert str(result) == ("Equivalent()" if name == "Equivalent" else "")


@pytest.mark.parametrize("name", ["And", "Or", "Xor", "Equivalent"])
@pytest.mark.parametrize("case", CASES[:-1])
def test_global_false_and_explicit_override(name, case):
    constructor = getattr(s, name)
    args = arguments(case)
    expected = constructor(*args)
    with s.evaluate(False):
        raw = constructor(*args)
        assert isinstance(raw, constructor)
        assert raw.args == args
        assert constructor(*args, evaluate=True) == expected
    assert constructor(*args) == expected
    assert raw.doit() == expected


@pytest.mark.parametrize("name", ["And", "Or", "Xor", "Equivalent"])
def test_reconstruction_and_truth_values(name):
    constructor = getattr(s, name)
    x, y = s.symbols("x y")
    raw = constructor(y, x, y, evaluate=False)
    assert raw.func(*raw.args, evaluate=False).args == (y, x, y)
    for xv, yv in itertools.product([False, True], repeat=2):
        values = [yv, xv, yv]
        expected = {
            "And": all(values),
            "Or": any(values),
            "Xor": sum(values) % 2 == 1,
            "Equivalent": len(set(values)) == 1,
        }[name]
        assert raw.subs({x: xv, y: yv}) == s.sympify(expected)


def test_xor_false_takes_precedence_over_remove_true():
    x = s.Symbol("x")
    result = s.Xor(s.true, x, x, remove_true=False, evaluate=False)
    assert isinstance(result, s.Xor)
    assert result.args == (s.true, x, x)
