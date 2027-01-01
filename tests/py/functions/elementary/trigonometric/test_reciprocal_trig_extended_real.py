"""``sec``/``csc``: SymPy's ``_eval_is_extended_real`` calls the evaluated
reciprocal's own method, which numbers, symbols, ``cosh`` and AccumBounds
lack (AttributeError); bela answers there. And ``sec.eval``'s ``rewrite(sec)`` rewrites the
hyperbolic functions too, so such an unevaluated ``sec`` can appear."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "sec(I*y, evaluate=False).is_extended_real",
    "sec(0, evaluate=False).is_extended_real",
    # Not csc(0, evaluate=False).is_real: SymPy answers False or raises
    # AttributeError depending on its unseeded assumption-handler shuffle.
    "sec(pi/3, evaluate=False).is_extended_real",
    "csc(pi/3, evaluate=False).is_extended_real",
    "csc(I*y, evaluate=False).is_extended_real",
    "sec(acos(y), evaluate=False).is_real",
    "sec(asec(y), evaluate=False).is_real",
    "sec(oo, evaluate=False).is_finite",
    "csc(nan, evaluate=False).is_extended_real",
    "sec(y, evaluate=False).is_extended_real",
    "sec(r, evaluate=False).is_extended_real",
    "sec(pi + x - sech(r))",
    "sec(pi + x - cosh(y))",
    "sec(pi + x + sinh(y))",
    "csc(pi + x - sinh(y))",
    "csc(pi + x - csch(y))",
    "sec(pi + x - csch(y))",
    "csc(pi + x - sech(r))",
    "(sec(pi + x - sech(r)).func.__name__, sec(pi + x - sech(r)).args)",
]

WITHOUT_A_METHOD_IN_SYMPY = {
    "sec(I*y, evaluate=False).is_extended_real": "None",
    "sec(0, evaluate=False).is_extended_real": "True",
    "sec(pi/3, evaluate=False).is_extended_real": "True",
    "sec(acos(y), evaluate=False).is_real": "None",
    "sec(oo, evaluate=False).is_finite": "None",
    "csc(nan, evaluate=False).is_extended_real": "None",
    "sec(pi + x - sech(r))": (
        "Mul(Integer(-1), sec(Add(Symbol('x'), Mul(Integer(-1), "
        "sec(Mul(I, Symbol('r', real=True)))))))"
    ),
    "(sec(pi + x - sech(r)).func.__name__, sec(pi + x - sech(r)).args)": (
        "('Mul', (-1, sec(x - sec(I*r))))"
    ),
    "sec(pi + x - cosh(y))": (
        "Mul(Integer(-1), sec(Add(Symbol('x'), Mul(Integer(-1), "
        "Pow(sec(Mul(I, Symbol('y'))), Integer(-1))))))"
    ),
}


@pytest.mark.parametrize("source", CASES)
def test_reciprocal_trig(source, sympy_reference):
    def run(module):
        ns = public(module)
        ns.update(
            x=module.Symbol("x"), y=module.Symbol("y"), r=module.Symbol("r", real=True)
        )
        try:
            v = eval(source, ns)
            return "ok", module.srepr(v) if isinstance(v, module.Basic) else repr(v)
        except Exception as e:  # noqa: BLE001 - compare the error
            return "err", type(e).__name__, str(e)

    expected = sympy_reference.expected_value(
        ("test_reciprocal_trig", source), lambda: run(sympy)
    )
    actual = run(sympy_bela)
    if expected[0] == "err":
        assert expected[1] == "AttributeError" and expected[2].endswith(
            "extended_real'"
        )
        assert actual == ("ok", WITHOUT_A_METHOD_IN_SYMPY[source])
        return
    if source == "sec(r, evaluate=False).is_extended_real":
        # A real r need not avoid the poles.
        assert actual == ("ok", "None")
        return
    assert actual == tuple(expected)


@pytest.mark.parametrize(
    "name, pole, regular",
    [
        ("tan", sympy_bela.pi / 2, 1),
        ("cot", 0, 1),
        ("sec", sympy_bela.pi / 2, 1),
        ("csc", 0, 1),
    ],
)
def test_real_trigonometric_argument_need_not_avoid_a_pole(name, pole, regular):
    f = getattr(sympy_bela, name)
    x = sympy_bela.Symbol("x", real=True)
    y = f(x)
    assert y.is_extended_real is None
    assert y.subs(x, pole).is_extended_real is False
    assert y.subs(x, regular).is_extended_real is True


@pytest.mark.parametrize("f", [sympy_bela.tan, sympy_bela.cot])
def test_tan_and_cot_are_not_real_off_the_real_line(f):
    z = sympy_bela.Symbol("z", real=False, finite=True)
    assert f(z).is_real is False
    assert f(z).is_extended_real is False
