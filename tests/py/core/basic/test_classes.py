"""The SymPy class hierarchy: classes, func/args, singletons, constructors."""

import pickle

import pytest
import sympy
import sympy_bela as _extensions
import sympy_bela._interop
import sympy_bela.sympy as s
from module_namespace import public
from sympy_bela.sympy import S
from sympy_bela.sympy.core.facts import InconsistentAssumptions
from sympy_bela.sympy.core.numbers import Pi, Zero


@pytest.fixture
def xy():
    return s.symbols("x y")


@pytest.mark.parametrize(
    "src",
    [
        "x",
        "x + y",
        "x*y",
        "x**y",
        "sin(x)",
        "atan2(x, y)",
        "Integer(2)",
        "Integer(0)",
        "Integer(1)",
        "Integer(-1)",
        "Rational(1, 2)",
        "Rational(2, 3)",
        "Float(1.5)",
        "pi",
        "E",
        "I",
        "oo",
        "-oo",
        "zoo",
        "nan",
        "exp(x)",
        "Abs(x)",
    ],
)
def test_same_class_names_and_bases_as_sympy(src):
    def mro(m):
        ns = public(m)
        ns.update(x=m.Symbol("x"), y=m.Symbol("y"))
        e = eval(src, ns)
        # bela's classes have SymPy's __module__ too
        return [
            c.__name__ for c in type(e).__mro__ if c.__module__.startswith("sympy.")
        ]

    ours = [n for n in mro(s) if n != "Base"]
    theirs = mro(sympy)
    assert ours == theirs


def test_func_args_roundtrip(xy):
    x, y = xy
    for e in [x + 2 * y, x * s.sin(y), x**y, s.atan2(x, y), s.exp(x + 1)]:
        assert e.func(*e.args) == e
    assert (x + 2 * y).args == (x, 2 * y)  # SymPy's argument order
    assert s.sin(x).func is s.sin


def test_flags(xy):
    x, y = xy
    assert (x + y).is_Add and (x * y).is_Mul and (x**y).is_Pow
    assert x.is_Symbol and x.is_Atom and not (x + y).is_Atom
    assert S.Half.is_Rational and not S.Half.is_Integer and S.One.is_Integer
    assert s.sin(x).is_Function and s.pi.is_NumberSymbol
    assert isinstance(x + y, s.Expr) and isinstance(s.Integer(3), s.Number)


def test_singletons(xy):
    x, _ = xy
    assert x - x is S.Zero and s.Integer(0) is S.Zero
    assert s.Rational(1, 2) is S.Half
    assert Zero() is S.Zero and Pi() is s.pi
    assert S(3) == 3 and S("x + 1") == x + 1


def test_unevaluated(xy):
    x, _ = xy
    e = s.Add(x, x, evaluate=False)
    assert e.args == (x, x) and e != 2 * x
    assert e.doit() == 2 * x
    assert s.Pow(2, 3, evaluate=False).args == (2, 3)
    assert s.sin(s.pi, evaluate=False).doit() == 0


def test_number_constructors():
    assert s.Rational(1, 0) is s.zoo and s.Rational(0, 0) is s.nan
    assert s.Rational("1/3") == s.Rational(1, 3)
    assert s.Rational(0.5) == S.Half
    assert s.Integer("12") == 12 and s.Integer(3.7) == 3
    assert s.Float("0.1") == s.Float(0.1)
    assert hash(s.Integer(3)) == hash(3) and s.Integer(0) == False


def test_number_arithmetic():
    assert s.Integer(7) // 2 == 3 and s.Rational(7, 2) % 1 == S.Half
    assert divmod(s.Integer(7), 3) == (2, 1)
    assert s.Integer(6) & 3 == 2 and ~s.Integer(5) == -6
    assert int(s.Rational(-7, 5)) == -1 and int(s.sqrt(10)) == 3
    assert s.Integer(12).factors() == {2: 2, 3: 1}
    assert sorted([s.Integer(3), S.Half, s.Float(0.7)]) == [S.Half, s.Float(0.7), 3]


def test_log_with_base(xy):
    x, _ = xy
    assert s.log(8, 2) == 3
    assert s.log(s.Rational(1, 8), 2) == -3
    assert s.log(x, 2) == s.log(x) / s.log(2)


def test_pickle(xy):
    x, y = xy
    p = s.Symbol("p", positive=True)
    for e in [x + s.sin(y), p, S.Half, s.Float(2.5), s.pi, s.Integer(10**30)]:
        assert pickle.loads(pickle.dumps(e)) == e
    assert pickle.loads(pickle.dumps(p)).is_positive


def test_pickle_undefined_function(xy):
    x, _ = xy
    f = s.Function("f")
    assert pickle.loads(pickle.dumps(f)) is f
    assert pickle.loads(pickle.dumps(f(x))) == f(x)
    g = s.Function("g", real=True, nargs=2)
    g2 = pickle.loads(pickle.dumps(g))
    assert g2 is g and g2.is_real and g2.nargs == s.FiniteSet(2)


def test_sympy_interop(xy):
    x, _ = xy
    assert sympy.sympify(x + 1) == sympy.Symbol("x") + 1
    assert s.sympify(sympy.Symbol("x") + 1) == x + 1


def test_errors():
    with pytest.raises(InconsistentAssumptions):
        s.Symbol("x", positive=True, negative=True)
    with pytest.raises(s.SympifyError):
        s.sympify("x +")
    # Basic() is an instance, as in SymPy, and keeps any argument (G24).
    assert str(s.Basic()) == "Basic()"
    o = object()
    assert s.Basic(o).args[0] is o


def test_dummy():
    x = s.Symbol("x")
    d, d2 = s.Dummy("x"), s.Dummy("x", positive=True)
    assert d != s.Dummy("x") and d != x and str(d) == "_x"
    assert isinstance(d, s.Symbol) and d.is_Dummy and d2.is_positive
    assert s.srepr(d2) == f"Dummy('x', positive=True, dummy_index={d2.dummy_index})"
    assert eval(s.srepr(d2), vars(s)) == d2
    assert pickle.loads(pickle.dumps(d)) == d
    assert (
        _extensions._interop.from_sympy_package(_extensions._interop.to_sympy_package(d2))
        == d2
    )
    assert (x + d).args == (x, d) and str(x + d) == "_x + x"


def test_evaluate_context(xy):
    x, y = xy
    with s.evaluate(False):
        e = x + x
        p = 2 * x * 3
        q = x / y
        n = s.Integer(2) + s.Integer(3)
        f = s.sin(s.pi)
    assert e.args == (x, x) and e != 2 * x and e.doit() == 2 * x
    assert p.args == (2 * x, 3) and str(p) == "(2*x)*3"
    assert s.srepr(q) == "Mul(Symbol('x'), Pow(Symbol('y'), Integer(-1)))"
    assert n.args == (2, 3) and f.args == (s.pi,)
    assert x + x == 2 * x  # restored on exit


def test_unevaluated_order_is_identity(xy):
    x, y = xy
    a, b = s.Add(x, y, evaluate=False), s.Add(y, x, evaluate=False)
    assert a != b and a == x + y and b != x + y  # as in SymPy
    assert s.Mul(3, x, evaluate=False) == 3 * x and s.Mul(x, 3, evaluate=False) != 3 * x
    assert s.Mul(x, 3, evaluate=False).args == (x, 3)


def test_as_basic_nested_tuple():
    from sympy_bela.sympy.core.basic import as_Basic

    assert as_Basic((1, (2, 3))) == s.Tuple(1, s.Tuple(2, 3))
    with pytest.raises(TypeError, match="Argument must be a Basic object"):
        as_Basic(object())


def test_atom_identity_and_ignored_options():
    x = s.Symbol("x")
    assert x.doit(deep=False, ignored=object()) is x
    for value in [s.S.true, s.S.false]:
        assert value.simplify(object(), anything=object()) is value
        assert value.expand(object(), anything=object()) is value
