import inspect

import pytest
import sympy_bela.sympy as s


def full_simplify(expr, **options):
    return s.simplify(expr, bela={"full_simplify": True, **options})


def test_explicit_opt_in_keeps_default_dialect():
    source = s.sqrt(5 + 2 * s.sqrt(6))
    target = s.sqrt(2) + s.sqrt(3)
    assert full_simplify(source) == target
    # The legacy positive timeout setting must not limit the search.
    assert s.simplify(source, bela={"full_simplify": True, "timeout_ms": 1}) == target
    # Plain simplify denests it too, and the option starts from its result.
    assert s.simplify(source) == target
    assert s.simplify(source, bela={"full_simplify": False}) == target
    assert "bela" not in inspect.signature(s.simplify).parameters
    x = s.Symbol("x")
    longer = (2 * x + 3) / (x**2 + 3 * x + 2)
    assert full_simplify(longer) != s.simplify(longer)
    assert full_simplify(longer, max_nodes=0) == s.simplify(longer)
    assert s.simplify(longer, bela={"full_simplify": True, "timeout_ms": 0}) == s.simplify(longer)
    with pytest.raises(ValueError, match="dialect options"):
        s.simplify(source, ratio=1, bela={"full_simplify": True})

    with pytest.raises(ValueError, match="unknown bela simplify option"):
        s.simplify(source, bela={"not_an_option": True})
    with pytest.raises(TypeError, match="mapping"):
        s.simplify(source, bela=True)


def test_total_real_guards_and_clip_boundaries():
    x = s.Symbol("x", real=True)
    source = s.Piecewise((-2, x < -2), (3, x > 3), (x, True))
    assert full_simplify(source) == s.Min(3, s.Max(-2, x))
    # Swapping the thresholds invalidates the candidate even though the
    # syntactic pattern is the same. Predicate order must be preserved.
    inverted = s.Piecewise((3, x < 3), (-2, x > -2), (x, True), evaluate=False)
    assert full_simplify(inverted) == s.simplify(inverted)
    assert full_simplify(inverted).subs(x, 0) == 3
    assert full_simplify(inverted).subs(x, 3) == -2
    z = s.Symbol("z")
    square = s.Pow(z**2, s.Rational(1, 2), evaluate=False)
    assert full_simplify(square) == s.simplify(square)


def test_seed_is_kept_at_search_cutoff():
    x = s.Symbol("x", real=True)
    source = (x**2 - 1) / (x + 1)
    assert full_simplify(source, max_nodes=0) == s.simplify(source) == x - 1
    assert full_simplify(source, timeout_ms=0) == s.simplify(source)


def test_multiple_angles_and_hyperbolic_contraction():
    x, y = s.symbols("x y", real=True)
    assert full_simplify(3 * s.sin(x) - 4 * s.sin(x) ** 3) == s.sin(3 * x)
    assert full_simplify(8 * s.cos(x) ** 4 - 8 * s.cos(x) ** 2 + 1) == s.cos(4 * x)
    pair = s.sin(x + y) * s.cos(y) - s.cos(x + y) * s.sin(y)
    assert full_simplify(pair) == s.sin(x)
    assert full_simplify(s.cosh(x) + s.sinh(x)) == s.exp(x)


def test_positive_base_guard_does_not_reassociate_unknown_powers():
    x, a, b = s.symbols("x a b", real=True)
    original = s.Pow(s.Pow(x, a, evaluate=False), b, evaluate=False)
    assert full_simplify(original) == s.simplify(original)


def test_keep_compact_dialect_log_form():
    x, z = s.symbols("x z", positive=True)
    y = s.Symbol("y")
    source = 2 * s.log(y) * s.log(x) * s.log(z) + s.log(x) + s.log(z)
    expected = s.log(y) * s.log(z ** s.log(x**2)) + s.log(x * z)
    assert s.simplify(source) == expected
    assert full_simplify(source) == expected
