"""Ordinary Laguerre uses its normalized confluent hypergeometric form."""

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from numeric_failures import same_unless_numeric_failure


def check_normalized_laguerre(value, degree, argument, operation):
    """The 1.14 fallback forgets mpmath's middle argument (alpha=0)."""
    s = sympy_bela
    ns = public(s)
    ns["x"] = s.Symbol("x")
    degree = eval(degree, ns)
    argument = eval(argument, ns)
    if "subs" in operation:
        argument = argument.subs(ns["x"], 0) if hasattr(argument, "subs") else argument
    degree, argument = s.sympify(degree), s.sympify(argument)
    unchanged = s.laguerre(degree, argument, evaluate=False)
    if getattr(value, "is_Relational", False):
        assert "Eq" in operation
        assert set(value.args) == {s.S.Zero, unchanged}
        return
    if value == unchanged:
        # An unevaluated value retains the exact arguments and their meaning.
        assert argument != 0
        return
    if argument == s.S.NaN:
        # mpmath may short-circuit 1F1 with a NaN argument to 1. A
        # nonconstant Laguerre function has no numerical value at NaN.
        assert s.srepr(value) == s.srepr(s.S.NaN)
        return
    with mpmath.workdps(60):

        def convert(e):
            if e.is_Float:
                e = s.Rational(e)
            return mpmath.mpf(str(e.evalf(60)))

        expected = mpmath.hyp1f1(-convert(degree), 1, convert(argument))
        if "Eq" in operation:
            assert value == (s.true if expected == 0 else s.false)
        else:
            assert mpmath.almosteq(convert(value), expected, rel_eps=2e-5, abs_eps=2e-5)


@pytest.mark.parametrize(
    "degree",
    [
        "Float('1.0',5)",
        "Float('2e10',30)",
        "Float('-1.0')",
        "Float('0.0')",
        "Float('0.5')",
        "EulerGamma",
        "2",
        "n",
    ],
)
@pytest.mark.parametrize(
    "argument", ["0", "1", "Float('0.5',30)", "x", "oo", "-oo", "nan", "zoo"]
)
@pytest.mark.parametrize(
    "operation", ["{e}", "({e}).evalf()", "Eq(0,{e})", "({e}).subs(x,0)"]
)
def test_laguerre_numeric_dispatch(degree, argument, operation):
    source = operation.format(e=f"laguerre({degree},{argument})")

    def run(module):
        ns = public(module)
        ns.update(x=module.Symbol("x"), n=module.Symbol("n"))
        try:
            return eval(source, ns)
        except NameError:
            raise
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__, str(error)

    ours, theirs = run(sympy_bela), run(sympy)
    if theirs == (
        "TypeError",
        "laguerre() missing 1 required positional argument: 'z'",
    ):
        check_normalized_laguerre(ours, degree, argument, operation)
        return
    if not isinstance(ours, tuple):
        ours = sympy_bela.srepr(ours)
    if not isinstance(theirs, tuple):
        theirs = sympy.srepr(theirs)
    if argument in ("oo", "-oo", "nan"):
        assert same_unless_numeric_failure(ours, theirs, evaluated="evalf" in operation)
    else:
        assert ours == theirs


def test_expand_a_power_with_a_laguerre_factor():
    s = sympy_bela
    x, y = s.symbols("x y")
    expanded = s.expand((s.laguerre(1.0, 0) * x) ** y)
    # L_1(0) = 1, so this is just x**y on the principal branch.
    assert expanded.subs({x: -4, y: s.S.Half}).evalf() == (2 * s.I).evalf()


def test_laguerre_at_nonzero_float_arguments():
    s = sympy_bela
    z = s.Rational(1, 4)
    # L_2(z) = 1 - 2*z + z**2/2, and L_{-1}(z) = exp(z).
    assert s.laguerre(2.0, z).evalf() == (1 - 2 * z + z**2 / 2).evalf()
    assert abs(s.laguerre(-1.0, z).evalf(30) - s.exp(z).evalf(30)) < s.Float("1e-28")
