"""Exact live-oracle contracts for native SISO control nodes."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela.sympy.physics.control.lti import TransferFunction


def normalize(m, value):
    if isinstance(value, (set, frozenset)):
        return tuple(sorted(normalize(m, v) for v in value))
    if isinstance(value, (list, tuple)):
        return tuple(normalize(m, v) for v in value)
    if isinstance(value, m.Basic):
        return m.srepr(value)
    if isinstance(value, dict):
        return tuple(
            sorted((normalize(m, k), normalize(m, v)) for k, v in value.items())
        )
    if type(value).__name__.lstrip("_") in ("UndefinedKind", "NumberKind"):
        return type(value).__name__
    return value


def compare(operation):
    def run(m):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s, t = m.symbols("s t")
        a = c.TransferFunction(1, s + 1, s)
        b = c.TransferFunction(s + 2, s**2 + 3 * s + 1, s)
        try:
            v = operation(m, c, s, t, a, b)
        except (
            TypeError,
            ValueError,
            AttributeError,
            NotImplementedError,
            m.SympifyError,
        ) as exc:
            return ("error", type(exc).__name__)
        return ("ok", normalize(m, v))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "operation",
    [
        lambda m, c, s, t, a, b: c.TransferFunction(1, 0, s),
        lambda m, c, s, t, a, b: c.TransferFunction(s, 1, s + 1),
        lambda m, c, s, t, a, b: c.TransferFunction.from_rational_expression(
            (s + 1) / (s**2 + 1)
        ),
        lambda m, c, s, t, a, b: c.TransferFunction.from_rational_expression(1),
        lambda m, c, s, t, a, b: c.Series(),
        lambda m, c, s, t, a, b: c.Parallel(a, 1),
        lambda m, c, s, t, a, b: c.Series(a, c.TransferFunction(1, t, t)),
        lambda m, c, s, t, a, b: c.Feedback(a, sign=0),
        lambda m, c, s, t, a, b: c.Feedback(c.TransferFunction(1, 1, s), sign=1),
        lambda m, c, s, t, a, b: a + b,
        lambda m, c, s, t, a, b: a - b,
        lambda m, c, s, t, a, b: a * b,
        lambda m, c, s, t, a, b: a / b,
        lambda m, c, s, t, a, b: 2 + a,
        lambda m, c, s, t, a, b: (s + 1) - a,
        lambda m, c, s, t, a, b: (s + 1) / a,
        lambda m, c, s, t, a, b: a ** (-2),
        lambda m, c, s, t, a, b: a**s,
        lambda m, c, s, t, a, b: c.Series(a, b).doit(),
        lambda m, c, s, t, a, b: c.Parallel(a, b).doit(),
        lambda m, c, s, t, a, b: c.Feedback(a, b).doit(),
        lambda m, c, s, t, a, b: c.Feedback(a, b, 1).doit(cancel=True, expand=True),
        lambda m, c, s, t, a, b: c.Feedback(a, b).den,
        lambda m, c, s, t, a, b: c.Feedback(a, b).sensitivity,
        lambda m, c, s, t, a, b: c.Series(a, c.Series(a, b)),
        lambda m, c, s, t, a, b: c.Parallel(a, c.Parallel(a, b)),
        lambda m, c, s, t, a, b: c.Series(a, b).to_expr(),
        lambda m, c, s, t, a, b: c.Parallel(a, b).to_expr(),
        lambda m, c, s, t, a, b: (
            c.Series(a, b).is_proper,
            c.Series(a, b).is_strictly_proper,
            c.Series(a, b).is_biproper,
        ),
        lambda m, c, s, t, a, b: (
            a.free_symbols,
            a.is_number,
            a.is_commutative,
            a.is_SISO,
            a.num_inputs,
            a.num_outputs,
        ),
        lambda m, c, s, t, a, b: a.subs(s, t),
        lambda m, c, s, t, a, b: a.xreplace({s: t}),
        lambda m, c, s, t, a, b: c.Series(a, b).rewrite(c.TransferFunction),
        lambda m, c, s, t, a, b: c.Feedback(a, b).rewrite(c.TransferFunction),
        lambda m, c, s, t, a, b: m.factor(
            c.TransferFunction(s**2 - 2 * s + 1, (s - 1) ** 3, s)
        ),
        lambda m, c, s, t, a, b: c.TransferFunction(s + 1, s + 2, s).evalf(8),
        lambda m, c, s, t, a, b: c.TransferFunction(s, s + 1, s).evalf(8),
        lambda m, c, s, t, a, b: c.TransferFunction(1, s, s).evalf(8),
        lambda m, c, s, t, a, b: c.TransferFunction(t, s + 1, s).evalf(),
        lambda m, c, s, t, a, b: c.TransferFunction(s + m.pi, s**2 + m.E, s).evalf(20),
        lambda m, c, s, t, a, b: c.TransferFunction.from_rational_expression(
            (t + 1) / (s + 1)
        ),
        lambda m, c, s, t, a, b: c.TransferFunction.from_rational_expression(
            (t + 1) / (t**2 + 2)
        ),
        lambda m, c, s, t, a, b: c.backward_diff(a, 0.5),
        lambda m, c, s, t, a, b: c.forward_diff(a, 0.1),
        lambda m, c, s, t, a, b: c.gbt(a, t, 0.3),
        lambda m, c, s, t, a, b: c.TransferFunction(s, 1, s).xreplace({s: m.pi}),
        lambda m, c, s, t, a, b: c.Series(a, b).func(*c.Series(a, b).args),
        lambda m, c, s, t, a, b: c.Feedback(a, b).func(*c.Feedback(a, b).args),
        lambda m, c, s, t, a, b: (a.assumptions0, a.kind, a.is_Atom),
        lambda m, c, s, t, a, b: c.Feedback(a, b).xreplace({a: m.Integer(1)}),
        lambda m, c, s, t, a, b: c.Series(a, b).simplify(),
        lambda m, c, s, t, a, b: c.Parallel(a, b).simplify(),
        lambda m, c, s, t, a, b: c.Feedback(a, b).simplify(),
        lambda m, c, s, t, a, b: c.Parallel(a, b).simplify(doit=False),
        lambda m, c, s, t, a, b: c.TransferFunction(s, s**2 + 1, s).eval_frequency(
            1 + m.I
        ),
        lambda m, c, s, t, a, b: c.Feedback(a, b, True),
        lambda m, c, s, t, a, b: c.Feedback(a, b, True).xreplace({s: t}),
        lambda m, c, s, t, a, b: a.poles(),
        lambda m, c, s, t, a, b: b.zeros(),
        lambda m, c, s, t, a, b: c.bilinear(a, m.Rational(1, 10)),
        lambda m, c, s, t, a, b: c.gbt(b, m.Rational(1, 10), m.Rational(1, 3)),
        lambda m, c, s, t, a, b: c.Series(a, b, a).doit(unused=1),
        lambda m, c, s, t, a, b: c.Parallel(a, b, a).doit(unused=1),
        lambda m, c, s, t, a, b: c.Series(c.Series(a, b), a),
    ],
)
def test_operations(operation):
    compare(operation)


@pytest.mark.parametrize(
    "kind",
    [
        "TransferFunction",
        "Series",
        "Parallel",
        "Feedback",
        "FeedbackSeries",
        "FeedbackBothSeries",
    ],
)
@pytest.mark.parametrize("printer", ["str", "srepr", "latex", "ascii", "unicode"])
def test_prints(kind, printer):
    def operation(m, c, s, t, a, b):
        obj = {
            "TransferFunction": a,
            "Series": c.Series(a, b),
            "Parallel": c.Parallel(a, b),
            "Feedback": c.Feedback(a, b),
            "FeedbackSeries": c.Feedback(c.Series(a, b), a),
            "FeedbackBothSeries": c.Feedback(c.Series(a, b), c.Series(b, a)),
        }[kind]
        if printer == "str":
            return str(obj)
        if printer in ("ascii", "unicode"):
            return m.pretty(obj, use_unicode=printer == "unicode", wrap_line=False)
        return getattr(m, printer)(obj)

    compare(operation)


@pytest.mark.parametrize("sign", [-1, 1])
@pytest.mark.parametrize("cancel", [False, True])
@pytest.mark.parametrize("expand", [False, True])
@pytest.mark.parametrize("series", [False, True])
def test_feedback_doit_flags(sign, cancel, expand, series):
    out = []
    for m in (sympy, sympy_bela):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s = m.Symbol("s")
        g = c.TransferFunction(s + 1, s * s + 3 * s + 2, s)
        h = c.TransferFunction(1, s + 2, s)
        if series:
            g = c.Series(g, h)
        result = c.Feedback(g, h, sign).doit(cancel=cancel, expand=expand, ignored=True)
        out.append(m.srepr(result))
    assert out[0] == out[1]


@pytest.mark.parametrize("name", ["Series", "Parallel"])
@pytest.mark.parametrize("protocol", range(pickle.HIGHEST_PROTOCOL + 1))
def test_connection_copy_pickle_and_to_expr(name, protocol):
    results = []
    for m in (sympy, sympy_bela):
        c = importlib.import_module(m.__name__ + ".physics.control.lti")
        s = m.Symbol("s")
        tf = c.TransferFunction(1, s + 1, s)
        obj = getattr(c, name)(tf, tf)
        expr = obj.to_expr()
        assert str(copy.copy(obj).to_expr()) == str(expr)
        assert str(copy.deepcopy(obj).to_expr()) == str(expr)
        if protocol < 2:
            with pytest.raises(NotImplementedError):
                pickle.dumps(obj, protocol)
        else:
            assert str(pickle.loads(pickle.dumps(obj, protocol)).to_expr()) == str(expr)
        results.append((str(expr), str(expr.args), type(expr).__name__))
    assert results[0] == results[1]


def factory_arguments(method, lib=sympy_bela):
    var = lib.Symbol("s")
    return {
        "from_coeff_lists": ([1, 0, 2], [1, 3], var),
        "from_zpk": ([0], [-1], 2, var),
        "from_rational_expression": ((var + 1) / (var + 2), var),
    }[method]


@pytest.mark.parametrize(
    "method", ["from_coeff_lists", "from_zpk", "from_rational_expression"]
)
def test_factory_result_type(method):
    values = factory_arguments(method)
    result = getattr(TransferFunction, method)(*values)
    assert type(result) is TransferFunction
    assert result.is_StateSpace_object is False


@pytest.mark.parametrize(
    "method", ["from_coeff_lists", "from_zpk", "from_rational_expression"]
)
def test_factory_subclass_result(method):
    class Derived(TransferFunction):
        pass

    result = getattr(Derived, method)(*factory_arguments(method))
    assert type(result) is Derived
    assert Derived.is_StateSpace_object is False


def test_rational_factory_reads_symbol_subclass_metadata():
    class SpecialSymbol(sympy_bela.Symbol):
        @property
        def free_symbols(self):
            return set()

    with pytest.raises(ValueError, match="Positional argument `var` not found"):
        TransferFunction.from_rational_expression(SpecialSymbol("x"))


@pytest.mark.parametrize("value", [1.5, 1 + 2j, 2j])
def test_builtin_numeric_coefficients_match_source(value):
    def run(package):
        lib = import_compat(package)
        cls = importlib.import_module(package + ".physics.control.lti").TransferFunction
        var = lib.Symbol("s")
        return str(cls.from_coeff_lists([value, 1], [1, 2], var)), str(
            cls.from_zpk([value], [], value, var)
        )

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("value", ["s", [1, 2], None])
def test_rational_factory_uses_strict_sympification(value):
    with pytest.raises(sympy_bela.SympifyError):
        TransferFunction.from_rational_expression(value, sympy_bela.Symbol("s"))


def test_default_constructor_does_not_sympify_time_variable():
    class Variable:
        def __pow__(self, power):
            return sympy_bela.Integer(1)

        def _sympy_(self):
            return sympy_bela.Symbol("s")

    with pytest.raises(TypeError, match="Variable input must be a Symbol"):
        TransferFunction.from_coeff_lists([1], [1], Variable())
