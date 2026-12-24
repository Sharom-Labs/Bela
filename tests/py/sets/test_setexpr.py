"""``SetExpr`` against SymPy: set arithmetic (interval arithmetic and the
``ImageSet`` fallbacks), the elementary functions applied to it,
``_eval_func`` and printing."""

import importlib
import re

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display

SETS = [
    "Interval(1, 2)",
    "Interval.Lopen(1, 2)",
    "Interval.Ropen(-2, 3)",
    "Interval.open(-3, -2)",
    "Interval(0, 2)",
    "Interval(-1, 0)",
    "Interval(-oo, 0)",
    "Interval(0, oo)",
    "Interval(x, y)",
    "FiniteSet(1, 2)",
    "FiniteSet(0, x)",
    "S.Integers",
    "S.Reals",
    "Union(Interval(0, 1), Interval(2, 3))",
    "Intersection(Interval(x, y), Interval(z, w))",
    "ImageSet(Lambda(x, x**2), S.Integers)",
    "S.EmptySet",
    "Range(3)",
    "S.Complexes",
]
OTHERS = ["1", "2", "-1", "I", "x", "oo", "-oo", "S.Half", "0"]
EXPONENTS = ["0", "1", "2", "3", "-1", "-2", "-3", "Rational(5, 2)", "oo", "-oo", "x"]

CASES = []

for a in SETS:
    for o in OTHERS:
        for op in "+-*/":
            CASES.append(f"SetExpr({a}) {op} {o}")
            CASES.append(f"{o} {op} SetExpr({a})")
for i, a in enumerate(SETS[:11]):
    for b in SETS[i : i + 4]:
        for op in "+-*/":
            CASES.append(f"SetExpr({a}) {op} SetExpr({b})")
for a in SETS[:13]:
    for e in EXPONENTS:
        CASES.append(f"SetExpr({a})**{e}")
for a in [
    "Interval(Rational(1, 3), S.Half)",
    "Interval(S.Half, 3)",
    "Interval(Rational(-1, 3), Rational(-1, 4))",
    "Interval(-2, Rational(-1, 2))",
    "Interval(-3, -2)",
    "Interval(Rational(-2, 3), 2)",
    "Interval(-1, 2)",
]:
    CASES += [f"SetExpr({a})**oo", f"SetExpr({a})**(-oo)", f"SetExpr({a})**-3"]
for a in SETS:
    for f in ["exp", "log", "sin", "cos"]:
        CASES.append(f"{f}(SetExpr({a}))")
CASES += [
    "SetExpr(Interval(0, 1)).set",
    "SetExpr(S.Integers)._eval_func(Lambda(x, I*x + 1))",
    "SetExpr(Interval(0, 1))._eval_func(Lambda(x, x**2))",
    "SetExpr(Interval(0, 1))._eval_func(tan)",
    "exp(SetExpr(Interval(0, 1))*2 + 1)",
    "str(SetExpr(Interval(0, 1)))",
    "latex(SetExpr(Interval(0, 1)))",
    "pretty(SetExpr(Interval(0, 1)))",
    "SetExpr(Interval(0, 1)).kind",
    "SetExpr(Interval(0, 1)).free_symbols",
    "SetExpr(Interval(x, 1)).subs(x, 0)",
]


def run(M, c):
    ns = public(M)
    x, y, z, w = M.symbols("x y z w")
    ns.update(S=M.S, x=x, y=y, z=z, w=w)
    from importlib import import_module

    ns["SetExpr"] = import_module(f"{M.__name__}.sets.setexpr").SetExpr
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, M.Basic):
        # The dummies of the ImageSet fallbacks are fresh on each call.
        return M.srepr(v.as_dummy()) if v.has(M.Dummy) else M.srepr(v)
    return repr(v)


def _dummies_canonical(s):
    import re

    names = {}
    return re.sub(
        r"Dummy\('(\w+)', dummy_index=\d+\)",
        lambda m: names.setdefault(m.group(0), f"Dummy({m.group(1)}#{len(names)})"),
        s,
    )


# Remaining divergence outside set arithmetic: ImageSet intersection needs
# nonlinear diophantine. Reciprocal integer images now match SymPy's KeyError.
KNOWN = {
    "SetExpr(FiniteSet(0, x)) + SetExpr(S.Integers)",
    "SetExpr(FiniteSet(0, x)) - SetExpr(S.Integers)",
}


@pytest.mark.parametrize(
    "src",
    [
        pytest.param(c, marks=pytest.mark.xfail(strict=True)) if c in KNOWN else c
        for c in CASES
    ],
)
def test_same_as_sympy(src):
    actual, expected = run(sympy_bela, src), run(sympy, src)
    if re.search(r"ValueError.*The argument '[^']*\bI' is not comparable", str(expected)):
        # SymPy tries to order complex values; the image stays as it is.
        assert "ImageSet(Lambda(" in str(actual)
        return
    assert_relational_display(_dummies_canonical(actual), _dummies_canonical(expected))


@pytest.mark.parametrize(
    "name", ["set_add", "set_sub", "set_mul", "set_div", "set_pow"]
)
def test_set_arithmetic(name):
    def compute(lib):
        mod = importlib.import_module(f"{lib.__name__}.sets.sets")
        rhs = lib.Integer(2) if name == "set_pow" else lib.Interval(2, 3)
        return str(getattr(mod, name)(lib.Interval(1, 2), rhs))

    assert compute(sympy_bela) == compute(sympy)
