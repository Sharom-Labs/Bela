"""Real-only error-function inversion: exact sets and exceptions vs live SymPy.

References are evaluated independently on every invocation (never bela caches).
Complex error-function fallback checks intentionally preserve the frozen baseline,
not SymPy's additional complex-domain capability.
"""

import importlib
import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

FUNCTIONS = ("erf", "erfc", "erfinv", "erfcinv")


def _namespace(engine):
    module = importlib.import_module(f"{engine.__name__}.solvers.solveset")
    ns = {
        name: getattr(engine, name) for name in dir(engine) if not name.startswith("_")
    }
    ns.update({name: getattr(module, name) for name in dir(module)})
    ns.update({name: engine.Symbol(name) for name in "xab"})
    return ns


def _evaluate(engine, source):
    try:
        result = eval(source, _namespace(engine))
        text = engine.srepr(result)
        seen = {}
        return re.sub(
            r"dummy_index=(\d+)",
            lambda m: f"dummy_index={seen.setdefault(m.group(1), len(seen))}",
            text,
        )
    except Exception as exc:  # noqa: BLE001 -- exact exception parity is tested
        return f"ERR {type(exc).__name__}: {exc}"


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize(
    "rhs",
    ["Rational(1,2)", "0", "1", "-1", "2", "3", "I", "a", "Symbol('r',real=True)"],
)
def test_real_error_targets(function, rhs):
    source = f"solveset({function}(x)-({rhs}),x,S.Reals)"
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize("rhs", ["Rational(1,2)", "a", "2", "oo", "-oo", "zoo", "nan"])
def test_real_error_invert_helpers(function, rhs):
    source = f"invert_real({function}(x),{rhs},x)"
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize("rhs", ["Rational(1,2)", "2"])
def test_real_error_low_level_does_not_intersect(function, rhs):
    source = f"_invert_real({function}(x),FiniteSet({rhs}),x)"
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize("function", FUNCTIONS)
@pytest.mark.parametrize(
    "argument",
    [
        "2*x-1",
        "-3*x+2",
        "Symbol('a',nonzero=True)*x+Symbol('b',real=True)",
        "Symbol('a',positive=True)*x+Symbol('b',real=True)",
    ],
)
def test_real_error_affine_parameters(function, argument):
    source = f"solveset({function}({argument})-Rational(1,2),x,S.Reals)"
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize(
    "source",
    [
        "solveset_real(erf(x)-S.Half,x)",
        "solveset_real(erfinv(x)-2,x)",
        "solveset_real(erfc(x)-1,x)",
        "solveset_real(erfcinv(x)-2,x)",
        "solveset(erf(x)-S.Half,x,Interval(0,1))",
        "solveset(erf(x)-S.Half,x,Interval(-2,0))",
        "solveset(erf(x)-2,x,Interval(0,1))",
        "invert_complex(erf(x),S.Half,x,domain=S.Reals)",
        "invert_real(erf(x),oo,x)",
        "solveset(erfinv(1/x)-2,x,S.Reals)",
        "solveset(erfinv(x),x,Interval(-1,1))",
        "solveset(erfcinv(x),x,Interval.open(0,2))",
        "solveset(erf(x),x,Interval.open(0,1))",
        "solveset(erf(x),x,FiniteSet(0,1))",
        "solveset(erf(x**2)-S.Half,x,S.Reals)",
        "solveset(erf(log(x))-S.Half,x,S.Reals)",
        "solveset(erf(1/x),x,S.Reals)",
        "solveset(erf(x)/(x-1),x,S.Reals)",
        "solveset((erf(x)-erf(1))/(x-1),x,S.Reals)",
        "solveset(erf(x)-erf(x),x,S.Reals)",
        "solveset(erf(0),x,S.Reals)",
        "solveset(erf(1),x,S.Reals)",
        "solveset(erf(x)-x,x,S.Reals)",
        "solveset(erf(x)+erfc(x)-1,x,S.Reals)",
        "solveset(Function('f')(x),x,S.Reals)",
        "(lambda p: solveset(erf(p)+S.Half,p,S.Reals))(Symbol('p',positive=True))",
        "(lambda p: solveset(erf(p)-S.Half,p,S.Reals))(Symbol('p',positive=True))",
        "solveset(erf(x)-oo,x,S.Reals)",
        "solveset(erfinv(x)-oo,x,S.Reals)",
        "solveset(erfcinv(x)-oo,x,S.Reals)",
        "domain_check(erf(1/x),x,0)",
        "solveset(Eq(erf(x),S.Half),x,S.Reals)",
        "solveset(erf(x)-S.Half,domain=S.Reals)",
        "solveset([erf(x)],x,S.Reals)",
        "solveset(erf(x),x,2)",
        "invert_real(erf(x),x,x)",
        "invert_real(erf(2),0,x)",
        "invert_real(erf(x),0,pi)",
        "solveset(exp(x)-1,x,S.Complexes)",
        "solveset(log(x)-1,x,S.Complexes)",
        "solveset(x**2+1,x,S.Complexes)",
    ],
)
def test_real_error_domains_completeness_fallback_and_errors(source):
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize(
    "rhs", ["-2", "Rational(3,2)", "sqrt(2)", "pi", "2.0", "I", "1+I"]
)
@pytest.mark.parametrize("argument", ["x", "2*x-1", "log(x)", "x**2"])
def test_real_error_numeric_domain_errors(rhs, argument):
    source = f"solveset(erf({argument})-({rhs}),x,S.Reals)"
    expected = _evaluate(sympy, source)
    assert expected == "ERR ValueError: erfinv(x) is defined only for -1 <= x <= 1"
    assert _evaluate(sympy_bela, source) == expected


@pytest.mark.parametrize(
    "domain",
    [
        "S.EmptySet",
        "FiniteSet(0)",
        "FiniteSet(1,2)",
        "S.Integers",
        "S.Rationals",
        "S.Naturals",
        "Interval(0,1)",
        "Interval.open(0,1)",
    ],
)
@pytest.mark.parametrize("rhs", ["S.Half", "2"])
@pytest.mark.parametrize("entry", ["solve", "invert"])
def test_real_error_subdomain_membership_queries(domain, rhs, entry):
    source = (
        f"solveset(erf(x)-{rhs},x,{domain})"
        if entry == "solve"
        else f"invert_complex(erf(x),{rhs},x,domain={domain})"
    )
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize(
    "domain",
    [
        # Coordinator reproductions: continuous membership must be validated
        # in the union's constituents, including a simplified real complement.
        "Union(Interval(-2,-1),Interval(1,2))",
        "Complement(S.Reals,FiniteSet(0))",
        # Empty and discrete union constituents must not acquire an eager
        # numerical real-membership check merely because the root is a union.
        "Union(S.EmptySet,S.EmptySet,evaluate=False)",
        "Union(S.Integers,FiniteSet(0),evaluate=False)",
        "Union(S.Rationals,FiniteSet(0),evaluate=False)",
        "Union(S.Naturals,FiniteSet(0),evaluate=False)",
        "Complement(S.Integers,FiniteSet(0))",
        # Mixed membership queries: intervals and nonzero finite comparisons
        # can still raise even alongside an unknown discrete predicate.
        "Union(Interval(-2,-1),S.Integers)",
        "Union(Interval(-2,-1),FiniteSet(0))",
        "Union(S.Integers,FiniteSet(sqrt(2)))",
    ],
)
@pytest.mark.parametrize("rhs", ["S.Half", "2"])
@pytest.mark.parametrize("entry", ["solve", "invert"])
def test_real_error_composite_domains(domain, rhs, entry):
    source = (
        f"solveset(erf(x)-{rhs},x,{domain})"
        if entry == "solve"
        else f"invert_complex(erf(x),{rhs},x,domain={domain})"
    )
    reference = _evaluate(sympy, source)
    if rhs == "2" and domain in (
        "Union(Interval(-2,-1),Interval(1,2))",
        "Complement(S.Reals,FiniteSet(0))",
    ):
        assert reference == "ERR ValueError: erfinv(x) is defined only for -1 <= x <= 1"
    assert _evaluate(sympy_bela, source) == reference


@pytest.mark.parametrize("argument", ["x+a", "a*x", "Symbol('r',real=True)*x"])
def test_real_error_numeric_inverse_in_symbolic_candidate(argument):
    # Numeric erfinv errors are not triggered merely by its presence in a
    # symbolic candidate: the real membership query remains unknown.
    source = f"invert_real(erf({argument}),2,x)"
    assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize("function", FUNCTIONS)
def test_complex_error_inversion(function):
    # SymPy's _invert_complex inverts these by f.inverse() too
    for source in (
        f"solveset({function}(x)-S.Half,x,S.Complexes)",
        f"invert_complex({function}(x),a,x)",
    ):
        assert _evaluate(sympy_bela, source) == _evaluate(sympy, source)


@pytest.mark.parametrize(
    ("equation", "expected"),
    [
        ("erf(x)-S.Half", "FiniteSet(erfinv(S.Half))"),
        ("erfinv(x)-2", "FiniteSet(erf(2))"),
        ("erfc(x)-S.Half", "Intersection(S.Reals,FiniteSet(erfcinv(S.Half)))"),
        ("erfcinv(x)-2", "FiniteSet(erfc(2))"),
        ("erf(x)-1", "S.EmptySet"),
        ("erfc(x)-2", "S.EmptySet"),
        ("erf(1/x)", "S.EmptySet"),
        ("(erf(x)-erf(1))/(x-1)", "S.EmptySet"),
        ("erf(x**2)-S.Half", "FiniteSet(sqrt(erfinv(S.Half)),-sqrt(erfinv(S.Half)))"),
        ("erf(0)", "S.Reals"),
    ],
)
def test_real_error_complete_expected_sets(equation, expected):
    reference = _evaluate(sympy, expected)
    assert not reference.startswith("ERR")
    source = f"solveset({equation},x,S.Reals)"
    assert _evaluate(sympy, source) == reference
    assert _evaluate(sympy_bela, source) == reference


def test_real_error_callback_result_reaches_native_inverter():
    for engine in (sympy, sympy_bela):

        class Identity(engine.Function):
            @classmethod
            def eval(cls, arg):
                return arg

        x = engine.Symbol("x")
        half = engine.S.Half
        assert engine.solveset(
            engine.erf(Identity(x)) - half, x, engine.S.Reals
        ) == engine.FiniteSet(engine.erfinv(half))


def test_real_error_callback_exception_propagates():
    for engine in (sympy, sympy_bela):

        class Explodes(engine.Function):
            @classmethod
            def eval(cls, arg):
                raise RuntimeError("error-function argument hook")

        x = engine.Symbol("x")
        with pytest.raises(RuntimeError, match="^error-function argument hook$"):
            engine.solveset(engine.erf(Explodes(x)), x, engine.S.Reals)
