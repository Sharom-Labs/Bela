"""`sympy.core.evalf`'s internals (`evalf`, `complex_accuracy`,
`scaled_zero`, `get_integer_part`, `as_mpmath`,
`_evalf_with_bounded_error`) and the mpmath conversions
(`_to_mpmath`, `_from_mpmath`, `mpmathify`) agree with SymPy's."""

import importlib
import math
from importlib import import_module

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from mpmath.libmp import finf, from_float


def _ev(m):
    return import_module(m.__name__ + ".core.evalf")


def _results(m):
    ev = _ev(m)
    x = m.Symbol("x")
    a = -8 + 3 * m.sqrt(3)
    return [
        ev.complex_accuracy((from_float(2.0), None, 35, None)),
        ev.complex_accuracy((from_float(2.0), from_float(10.0), 35, 100)),
        ev.complex_accuracy((from_float(2.0), from_float(1000.0), 35, 100)),
        ev.complex_accuracy((from_float(2.0), from_float(1000.0), 100, 35)),
        ev.complex_accuracy(finf) == math.inf,
        ev.complex_accuracy(m.zoo) == math.inf,
        ev.scaled_zero(100),
        ev.scaled_zero(100, -1),
        ev.scaled_zero(([1], 1, 100, 1)),
        ev.evalf(m.S.Zero, 15, {}),
        ev.evalf(m.Sum(0, (x, 1, 2)), 15, {}),
        ev.evalf(a, 1, {}),
        ev.evalf(m.AlgebraicNumber(a), 1, {}),
        ev.evalf(m.pi, 20, {}),
        ev.evalf(m.I * m.pi, 20, {}),
        ev.evalf(2 - 3 * m.I, 30, {}),
        ev.get_integer_part(m.S.Half, -1, {}, True),
        ev.get_integer_part(m.Rational(-1, 2), 1, {}, True),
        ev.get_integer_part(m.pi * 10, 1, {}),
        ev.as_mpmath(0.0, 10, {"chop": True}) == 0,
        ev.as_mpmath(m.pi, 20, {}),
        m.sqrt(3)._to_mpmath(20)._mpf_,
        m.S(3.2)._to_mpmath(20)._mpf_,
        m.Integer(7)._to_mpmath(20),
        str(m.Expr._from_mpmath(mpmath.mpf("1.5"), 20)),
        str(m.Expr._from_mpmath(m.I._to_mpmath(15), 15)),
        mpmath.mpmathify(m.Integer(1)),
        mpmath.mpmathify(m.S.Half),
        mpmath.mpmathify(m.I),
        mpmath.mpmathify(1 + 2 * m.I),
        mpmath.mpmathify(2 * m.I),
        mpmath.mpmathify(1.0 + 2.0 * m.I),
        m.oo.evalf(chop=True) == mpmath.inf,
        (-m.oo).evalf(chop=True) == mpmath.ninf,
    ]


def test_evalf_internals_as_sympy():
    assert _results(sympy_bela) == _results(sympy)


@pytest.mark.parametrize("m", [sympy_bela, sympy])
def test_errors(m):
    ev = _ev(m)
    with pytest.raises(ValueError):
        ev.get_integer_part(m.zoo, 1, {})
    with pytest.raises(ValueError):
        ev.scaled_zero(ev.scaled_zero(100))
    with pytest.raises(ValueError):
        ev.scaled_zero(100, 2)
    for eps in (m.Rational(0), -m.pi, m.I):
        with pytest.raises(ValueError):
            ev._evalf_with_bounded_error(m.pi, eps)
    with pytest.raises(TypeError):
        m.Expr._from_mpmath(1, 10)


@pytest.mark.parametrize("x0", ["pi", "2 - 3*I", "Rational(1234, 10**8)"])
def test_bounded_error(x0):
    def run(m):
        ev = _ev(m)
        x = eval(x0, public(m))
        return ev._evalf_with_bounded_error(x, m.Rational(1, 1000))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("m", [sympy_bela, sympy])
def test_add_terms_sum_cancellation_and_extreme_exponents(m):
    add_terms = _ev(m).add_terms
    one = (0, 1, 0, 1)
    minus_one = (1, 1, 0, 1)
    assert add_terms([(one, 20), (one, 20)], 20, 15) == ((0, 1, 1, 1), 21)
    assert add_terms([(one, 20), (minus_one, 10)], 20, 15) == (([0], 1, -9, 1), -1)
    huge = 10**40
    assert add_terms([(one, 20), ((0, 1, huge, 1), 20)], 20, 15) == (
        (0, 1, huge, 1),
        20,
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_symbol_evalf_without_answer_returns_self(lib):
    x = lib.Symbol("x")
    assert x._evalf(53.0) is x


@pytest.mark.parametrize("prec", [1, 5, 20, 53, 80, 150])
@pytest.mark.parametrize(
    "text",
    ["Float('1.234567890123456789',50)", "Float('0',50)", "Rational(1,3)", "x+1"],
)
def test_evalf_subs_precision(prec, text):
    x = sympy_bela.Symbol("x")
    sx = sympy.Symbol("x")
    values = {x: sympy_bela.sympify(text), "raw": 3.5, 2: 2}
    expected = _ev(sympy).evalf_subs(prec, {sx: sympy.sympify(text), "raw": 3.5, 2: 2})
    saved = values.copy()
    result = _ev(sympy_bela).evalf_subs(prec, values)
    assert {str(k): str(v) for k, v in result.items()} == {
        str(k): str(v) for k, v in expected.items()
    }
    assert result[x].is_Float == expected[sx].is_Float
    if expected[sx].is_Float:
        assert result[x]._prec == expected[sx]._prec
    assert values == saved
    assert result is not values


def test_evalf_subs_unused_precision():
    actual, reference = _ev(sympy_bela).evalf_subs, _ev(sympy).evalf_subs
    assert actual(None, {}) == reference(None, {}) == {}
    assert actual(None, {"x": 2}) == {"x": sympy_bela.Integer(2)}


def test_fastlog_of_zero_mantissa():
    fastlog = _ev(sympy_bela).fastlog
    assert fastlog([0, 0, 0, 0]) == 0
    assert fastlog((0, 0, 0, 0)) == float("-inf")


def test_check_target_error_text_and_class():
    ev = _ev(sympy_bela)
    with pytest.raises(ev.PrecisionExhausted) as error:
        ev.check_target(sympy_bela.Symbol("x"), ((0, 1, 0, 1), None, 10, None), 53)
    assert str(error.value) == (
        "Failed to distinguish the expression: \n\nx\n\nfrom zero. Try simplifying "
        "the input, using chop=True, or providing a higher maxn for evalf"
    )


@pytest.mark.parametrize("source", ["0", "1", "pi", "I*pi", "sqrt(2)+I*sqrt(3)"])
@pytest.mark.parametrize("prec", [20, 53, 150])
def test_evalf_raw_parts(source, prec):
    expected = _ev(sympy).evalf(sympy.sympify(source), prec, {})
    assert _ev(sympy_bela).evalf(sympy_bela.sympify(source), prec, {}) == expected


@pytest.mark.parametrize("source", ["7/3", "-7/3", "pi+I*sqrt(2)", "-pi-I*sqrt(2)"])
@pytest.mark.parametrize("no", [-1, 1])
@pytest.mark.parametrize("ints", [False, True])
def test_get_integer_part(source, no, ints):
    expected = _ev(sympy).get_integer_part(sympy.sympify(source), no, {}, ints)
    assert (
        _ev(sympy_bela).get_integer_part(sympy_bela.sympify(source), no, {}, ints)
        == expected
    )


def test_evalf_options_substitutions_and_no_input_mutation():
    options = {
        "subs": {sympy_bela.Symbol("x"): sympy_bela.pi},
        "maxprec": 200,
        "chop": False,
        "strict": True,
        "quad": None,
    }
    before = repr(options)
    expected = _ev(sympy).evalf(
        sympy.Symbol("x"),
        80,
        {
            "subs": {sympy.Symbol("x"): sympy.pi},
            "maxprec": 200,
            "chop": False,
            "strict": True,
            "quad": None,
        },
    )
    assert _ev(sympy_bela).evalf(sympy_bela.Symbol("x"), 80, options) == expected
    assert repr(options) == before


def test_evalf_strict_conversion_and_options_argument():
    actual = _ev(sympy_bela)
    from sympy_bela.sympy.core.sympify import SympifyError

    with pytest.raises(SympifyError):
        actual.evalf("pi", 53, {})
    with pytest.raises(TypeError):
        actual.evalf(sympy_bela.pi, 53, [])
    with pytest.raises(TypeError):
        actual.evalf(sympy_bela.pi, 53, {"maxprec": None})
    assert actual.evalf(sympy_bela.pi, 53, None) == actual.evalf(sympy_bela.pi, 53, {})


CONVERGENCE_POLYNOMIALS = [
    "0",
    "1",
    "n",
    "-n",
    "n**2",
    "n+x",
    "x*n+y",
    "I*n+1",
    "oo*n",
    "1.0*n+1",
    "sin(n)",
    "1/n",
    "Poly(n,n)",
    "Poly(n+x,n)",
    "sqrt(2)*n+x",
    "n**2+1",
]


def _outcome(call):
    try:
        return "result", repr(call())
    except Exception as error:  # noqa: BLE001 - compare the public exception contract
        return type(error).__name__, str(error)


@pytest.mark.parametrize("numer", CONVERGENCE_POLYNOMIALS)
@pytest.mark.parametrize("denom", CONVERGENCE_POLYNOMIALS)
def test_check_convergence(numer, denom):
    def evaluate(lib):
        return _ev(lib).check_convergence(
            lib.sympify(numer), lib.sympify(denom), lib.Symbol("n")
        )

    assert _outcome(lambda: evaluate(sympy_bela)) == _outcome(lambda: evaluate(sympy))


def test_check_convergence_signature_and_result_types():
    import inspect

    helper = _ev(sympy_bela).check_convergence
    assert str(inspect.signature(helper)) == "(numer, denom, n)"
    n = sympy_bela.Symbol("n")
    rate, constant, power = helper(1, 1, n)
    assert type(rate) is int
    assert constant is sympy_bela.S.One
    assert type(power) is int
    assert helper(0, 0, n)[0] is sympy_bela.S.NaN


def test_subs_evalf_precision_and_duplicate_n():
    x = sympy_bela.Symbol("x")
    v = sympy_bela.Subs(x + 1, x, 2)
    assert str(v.evalf(prec=20)) == "3.0000000000000000000"
    with pytest.raises(TypeError, match="multiple values for argument 'n'"):
        v.evalf(n=30)


def test_subs_evalf_forwards_user_result_verbatim(monkeypatch):
    seen = []
    sentinel = object()

    class Result:
        def evalf(self, *args, **kwargs):
            seen.append((args, kwargs))
            return sentinel

    def doit(self, **kwargs):
        seen.append(kwargs)
        return Result()

    monkeypatch.setattr(sympy_bela.Subs, "doit", doit)
    x = sympy_bela.Symbol("x")
    value = sympy_bela.Subs(x + 1, x, 2)
    assert value.evalf(22, chop=True) is sentinel
    assert seen == [{}, ((22,), {"chop": True})]


@pytest.mark.parametrize(
    "kind,value",
    [
        ("integer", "0"),
        ("integer", "1234"),
        ("rational", "2/3"),
        ("float", "Float('2.5')"),
    ],
)
def test_evalf_number_parts(kind, value):
    def run(lib):
        mod = importlib.import_module(f"{lib.__name__}.core.evalf")
        return getattr(mod, f"evalf_{kind}")(lib.sympify(value), 20, {})

    assert run(sympy_bela) == run(sympy)


def outcome(call):
    try:
        v = call()
        return (type(v).__name__, str(v))
    except Exception as e:  # noqa: BLE001 -- exact reference exception parity
        return (type(e).__name__, str(e))


@pytest.mark.parametrize(
    "value",
    [
        None,
        (),
        [],
        (0, 0, 0, 0),
        (0, 1, 0, 1),
        (0, 0, 2, 1),
        ([1], 1, 2, 1),
        ([1], 1, 2, 0),
        (0,),
        [0],
    ],
)
@pytest.mark.parametrize("scaled", [False, True])
def test_evalf_iszero(value, scaled):
    def run(lib):
        fn = importlib.import_module(f"{lib.__name__}.core.evalf").iszero
        return outcome(lambda: fn(value, scaled))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("negative", [False, True])
def test_infinity_evalf_ignores_options(negative):
    def run(lib):
        value = -lib.oo if negative else lib.oo
        return value.evalf("ignored", arbitrary=object()) is value

    assert run(sympy_bela) == run(sympy) == True


def test_evalf_substitutions_distinguish_an_undefined_class_from_its_application():
    s = sympy_bela
    x = s.Symbol("x")
    f = s.Function("f")
    assert f(x).evalf(subs={f: 1}) == f(x)
    assert f(x).evalf(subs={f: 1, f(x): 2}) == s.Float(2)
