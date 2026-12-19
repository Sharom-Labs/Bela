"""Cross-feature parity: existing simplification/rationalization inside callback LU."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def outcome(lib, source, immutable, action):
    x = lib.Symbol("x")
    scope = {
        name: getattr(lib, name)
        for name in ("Pow", "Rational", "sqrt", "sin", "radsimp")
    }
    scope["x"] = x
    q = lib.powdenest(eval(source, scope), force=False)
    cls = lib.ImmutableMatrix if immutable else lib.Matrix
    matrix = cls([[q, 1], [1, 0]])
    rhs = cls([[q + 1], [1]])
    calls = []

    def zero(e):
        calls.append(lib.srepr(e))
        return lib.powdenest(e, force=False).expand().is_zero

    if action == "solve":
        result = matrix.LUsolve(rhs, iszerofunc=zero)
    else:
        result = matrix.LUdecomposition(iszerofunc=zero, rankcheck=True)

    def describe(value):
        if isinstance(value, (tuple, list)):
            return type(value).__name__, tuple(describe(v) for v in value)
        if getattr(value, "is_Matrix", False):
            return type(value).__name__, value.shape, tuple(lib.srepr(e) for e in value)
        return type(value).__name__, repr(value)

    return lib.srepr(q), describe(result), calls


@pytest.mark.parametrize(
    "source",
    [
        "Pow(Pow(x, 2, evaluate=False), Rational(1, 2), evaluate=False)",
        "sqrt(sin(x)**2)",
        "radsimp(1/(sqrt(2) + sqrt(3)))",
    ],
)
@pytest.mark.parametrize("immutable", [False, True])
@pytest.mark.parametrize("action", ["solve", "decompose"])
def test_simplification_and_radsimp_with_lu_callbacks(source, immutable, action):
    assert outcome(sympy_bela, source, immutable, action) == outcome(
        sympy, source, immutable, action
    )


@pytest.mark.parametrize(
    "function,rhs",
    [("erf", "S.Half"), ("erfc", "1"), ("erfinv", "2"), ("erfcinv", "2")],
)
@pytest.mark.parametrize("immutable", [False, True])
def test_real_error_roots_with_callback_lu(function, rhs, immutable):
    def run(lib):
        x = lib.Symbol("x")
        target = lib.S.Half if rhs == "S.Half" else lib.Integer(rhs)
        roots = lib.solveset(getattr(lib, function)(x) - target, x, lib.S.Reals)
        assert isinstance(roots, lib.FiniteSet)
        assert len(roots) == 1
        root = next(iter(roots))
        cls = lib.ImmutableMatrix if immutable else lib.Matrix
        matrix = cls([[1, 1], [0, 1]])
        calls = []

        def zero(entry):
            calls.append(lib.srepr(entry))
            return entry.is_zero

        result = matrix.LUsolve(cls([root, 0]), iszerofunc=zero)
        assert result == cls([root, 0])
        return lib.srepr(roots), type(result).__name__, lib.srepr(result), calls

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("rhs", ["S.Half", "2"])
@pytest.mark.parametrize(
    "domain",
    [
        "Union(Interval(-2,-1),Interval(1,2))",
        "Complement(S.Reals,FiniteSet(0))",
        "Union(S.Integers,FiniteSet(S.Half))",
        "Union(S.Integers,FiniteSet(sqrt(2)))",
        "Union(S.Integers,FiniteSet(0),evaluate=False)",
        "S.EmptySet",
    ],
)
def test_real_error_composite_domains(rhs, domain):
    def run(lib):
        ns = {
            name: getattr(lib, name)
            for name in ("S", "Union", "Interval", "Complement", "FiniteSet", "sqrt")
        }
        x = lib.Symbol("x")
        try:
            result = lib.solveset(lib.erf(x) - eval(rhs, ns), x, eval(domain, ns))
            return lib.srepr(result)
        except ValueError as exc:
            return type(exc).__name__, str(exc)

    expected = run(sympy)
    if rhs == "2" and domain in {
        "Union(Interval(-2,-1),Interval(1,2))",
        "Complement(S.Reals,FiniteSet(0))",
        "Union(S.Integers,FiniteSet(S.Half))",
        "Union(S.Integers,FiniteSet(sqrt(2)))",
    }:
        assert expected == ("ValueError", "erfinv(x) is defined only for -1 <= x <= 1")
    assert run(sympy_bela) == expected
