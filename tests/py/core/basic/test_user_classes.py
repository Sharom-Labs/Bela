"""User-defined subclasses of ``Basic`` and ``Expr`` against SymPy.

The same classes are defined over SymPy and over bela (``namespace``), and
each case is a source string evaluated in both; results compare by
``srepr`` (and ``str``) for expressions, recursively inside containers.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def namespace(m):
    """User classes written against the module ``m`` (sympy or sympy_bela), as
    SymPy users write them."""
    if m is sympy:
        from sympy.core.operations import AssocOp, LatticeOp
        from sympy.core.singleton import Singleton
    else:
        from sympy_bela.sympy.core.operations import AssocOp, LatticeOp
        from sympy_bela.sympy.core.singleton import Singleton

    Basic, Expr, AtomicExpr, S = m.Basic, m.Expr, m.AtomicExpr, m.S

    class B(Basic):
        pass

    class E(Expr):
        """No assumptions at all: not even commutative."""

    class C(Expr):
        is_commutative = True

    class R(Expr):
        is_real = True
        is_commutative = True

    class Sq(Expr):
        """Evaluates in __new__, and has assumption, derivative and printer
        hooks."""

        is_commutative = True

        def __new__(cls, a):
            a = m.sympify(a)
            if a.is_Number:
                return a**2
            return super().__new__(cls, a)

        def _eval_is_nonnegative(self):
            if self.args[0].is_real:
                return True
            return None

        def _eval_is_zero(self):
            return self.args[0].is_zero

        def _eval_derivative(self, s):
            a = self.args[0]
            return 2 * a * a.diff(s)

        def _sympystr(self, printer):
            return f"[{printer._print(self.args[0])}]^2"

        def _latex(self, printer):
            return r"\left[" + printer._print(self.args[0]) + r"\right]^{2}"

        def doit(self, **hints):
            return self.args[0] ** 2

        def _eval_evalf(self, prec):
            return (self.args[0] ** 2).evalf(
                m.prec_to_dps(prec) if m is sympy_bela else None
            )

    class Sub(Expr):
        is_commutative = True

        def _eval_subs(self, old, new):
            if old == self.args[0]:
                return Sub(new, evaluate_marker)

    evaluate_marker = m.Integer(7)

    class Exp(Expr):
        is_commutative = True

        def _eval_expand_basic(self, **hints):
            return self.args[0] + 1

        def as_real_imag(self, deep=True, **hints):
            return (self.args[0], S.Zero)

    class Diff(Expr):
        is_commutative = True
        _diff_wrt = True

    class At(AtomicExpr):
        is_commutative = True
        is_positive = True

    class Prec(Expr):
        is_commutative = True
        precedence = 40

    class K(Expr, metaclass=Singleton):
        is_commutative = True
        is_integer = True
        is_positive = True

    class Pw(Expr):
        """Powers and conjugates of its own."""

        is_commutative = True

        def _eval_power(self, e):
            if e.is_Integer:
                return Pw(self.args[0] * e)
            return None

        def _eval_conjugate(self):
            return Pw(-self.args[0])

    class Attr(Expr):
        """Keeps an attribute set in __new__."""

        is_commutative = True

        def __new__(cls, a):
            obj = super().__new__(cls, a)
            obj.label = "lbl"
            return obj

    class MyAssoc(AssocOp):
        identity = S.One

    class join(LatticeOp):
        zero = m.Integer(0)
        identity = m.Integer(1)

    x, y, z = m.symbols("x y z")
    p = m.Symbol("p", positive=True)
    import pickle

    ns = dict(vars(m))
    ns["pickle"] = pickle
    ns.update(
        B=B,
        E=E,
        C=C,
        R=R,
        Sq=Sq,
        Sub=Sub,
        Exp=Exp,
        Diff=Diff,
        At=At,
        Prec=Prec,
        K=K,
        Attr=Attr,
        Pw=Pw,
        MyAssoc=MyAssoc,
        join=join,
        x=x,
        y=y,
        z=z,
        p=p,
    )
    return ns


NS = {"sympy": namespace(sympy), "sympy_bela": namespace(sympy_bela)}

CASES = [
    # construction, args, equality, hashing
    "B(x)",
    "B(x).args",
    "B(x, B(y)).args",
    "B(x) == B(x)",
    "B(x) == B(y)",
    "B(x) == E(x)",
    "B(x).func(*B(x).args) == B(x)",
    "hash(B(x)) == hash(B(x))",
    "Basic()",
    "Basic(x, Basic())",
    "Atom()",
    "Sq(3)",
    "Sq(x)",
    "Sq(x).args",
    "Sq(x).func(y)",
    "Sq(x).func(2)",
    "Attr(x).label",
    "(x + Attr(x)).args[1].label",
    # printing
    "str(B(x, y))",
    "srepr(B(x, y))",
    "str(x + E(x))",
    "srepr(x + E(x))",
    "str(Sq(x) + 1)",
    "srepr(Sq(x) + 1)",
    "str(Sq(x)*y)",
    "str(Prec(x)*y)",
    "str(Prec(x)**2)",
    "str(-Prec(x))",
    "str(At())",
    "srepr(At())",
    "srepr(At() + x)",
    "str(join(5, 4, 3, 2))",
    "latex(Sq(x) + 1)",
    "latex(C(x) + 1)",
    # ordering inside Add and Mul
    "srepr(C(x) + x + sin(x) + 1)",
    "srepr(C(y) + C(x) + R(x))",
    "srepr(2*C(x)*x*sin(x))",
    "srepr(R(x)*C(x)*At())",
    "srepr(C(x)**2*C(x))",
    "srepr((x*C(x))**3)",
    "srepr(x/C(x))",
    "str(C(x)/R(x) - 1)",
    "sorted([C(y), C(x), R(x), x, sin(x), S(2), At()], key=default_sort_key)",
    # noncommutative instances (no is_commutative)
    "E(x).is_commutative",
    "(x + E(x)).is_commutative",
    "(x*E(x)).is_commutative",
    "srepr(E(y)*x*E(x)*2*E(y))",
    "E(x)*E(y) == E(y)*E(x)",
    "srepr(E(x)*E(x)*E(y))",
    "srepr(E(x)*E(y)/E(x))",
    "srepr((E(x)*E(y))**2)",
    "srepr(2*(x + E(x)))",
    "srepr(E(x)*E(y) + 2*E(x)*E(y))",
    "str(E(x)*E(y)**-1)",
    "(E(y)*x*E(x)).args",
    "srepr(expand((E(x) + 1)*E(y)))",
    "srepr(expand((E(x) + E(y))**2))",
    "srepr(expand((E(x)*E(y))**2))",
    # subs and xreplace
    "C(x).subs(x, y)",
    "(x + C(x)).subs(x, 2)",
    "(C(x) + 1).subs(C(x), y)",
    "Sq(x).subs(x, 3)",
    "(x*Sq(x)).subs(x, y)",
    "Sub(x).subs(x, y)",
    "(Sub(x) + x).subs(x, 2)",
    "B(x, y).xreplace({x: y})",
    "(x + C(x)).xreplace({C(x): z})",
    "MyAssoc(x, MyAssoc(y, z)).subs(x, MyAssoc(y, z)).args",
    # diff
    "diff(C(x), x)",
    "diff(C(y), x)",
    "diff(x*C(x), x)",
    "diff(C(x), x, 2)",
    "diff(Sq(x**2), x)",
    "diff(sin(Sq(x)), x)",
    "diff(At(), x)",
    "diff(Diff(x)**2, Diff(x))",
    "diff(C(x), C(x))",
    # assumptions
    "R(x).is_real",
    "R(x).is_complex",
    "(R(x) + p).is_real",
    "(R(x)**2).is_nonnegative",
    "C(x).is_real",
    "Sq(x).is_nonnegative",
    "Sq(p).is_nonnegative",
    "(Sq(p) + p).is_positive",
    "Sq(x).is_zero",
    "Sq(p).is_zero",
    "At().is_positive",
    "(At() + p).is_positive",
    "At().is_number",
    "C(S(2)).is_number",
    "C(x).is_number",
    "K().is_integer",
    "(K() + 1).is_positive",
    # expand, evalf, doit, as_real_imag
    "Exp(x).expand()",
    "expand(2*Exp(x))",
    "re(Exp(x))",
    "expand(Exp(x), complex=True)",
    "Sq(x).doit()",
    "(Sq(x) + x).doit()",
    "Sq(Rational(1, 3)*y).subs(y, 1)",
    "C(Rational(1, 3)).n()",
    "(x + C(Rational(1, 3))).n()",
    # singletons
    "K() is K()",
    "S.K is K()",
    "srepr(2*K()*x)",
    # AssocOp and LatticeOp
    "MyAssoc(x, MyAssoc(y, z)).args",
    "MyAssoc(MyAssoc(x, y), z).args",
    "MyAssoc(x).args",
    "MyAssoc(x, MyAssoc(y, z, evaluate=False)).args",
    "MyAssoc(MyAssoc(y, z), x, evaluate=False).args",
    "join(join(2, 3), 4) == join(2, join(3, 4))",
    "join(2, 3) == join(3, 2)",
    "join(0, 2)",
    "join(1, 2)",
    "join(2, 2)",
    "join()",
    "join(1, 4, 2, 3, 1, 3, 2) == join(2, 3, 4)",
    "join.make_args(join(2, 3, 4)) == {S(2), S(3), S(4)}",
    "join(x, y).args",
    # matching and traversal
    "C(x).match(C(Wild('a')))",
    "(C(x) + 1).match(Wild('b') + 1)",
    "(C(x) + 1).has(x)",
    "(C(x) + 1).has(C)",
    "C(x).atoms()",
    "B(B(), x).atoms()",
    "C(x).free_symbols",
    # _eval_power and _eval_conjugate
    "Pw(x)**3",
    "Pw(x)**y",
    "(2*Pw(x))**2",
    "conjugate(Pw(x))",
    "conjugate(C(x))",
    "conjugate(R(x))",
    # pickling
    "pickle.loads(pickle.dumps(C(x) + 1)) == C(x) + 1",
    "pickle.loads(pickle.dumps(B(x, y)))",
]


def _canon(v):
    if isinstance(v, (sympy.Basic, sympy_bela.Basic)):
        mod = sympy if isinstance(v, sympy.Basic) else sympy_bela
        return ("expr", mod.srepr(v), str(v))
    if isinstance(v, (list, tuple)):
        return (type(v).__name__, [_canon(a) for a in v])
    if isinstance(v, (set, frozenset)):
        return ("set", sorted(repr(_canon(a)) for a in v))
    if isinstance(v, dict):
        return (
            "dict",
            sorted((repr(_canon(k)), repr(_canon(w))) for k, w in v.items()),
        )
    if isinstance(v, type):
        return ("class", v.__name__)
    return ("value", repr(v))


def _run(src, which):
    try:
        return _canon(eval(src, NS[which]))
    except Exception as e:  # noqa: BLE001
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_against_sympy(src):
    assert _run(src, "sympy_bela") == _run(src, "sympy")


def test_hook_errors_propagate():
    class Bad(sympy_bela.Expr):
        is_commutative = True

        def _eval_is_positive(self):
            raise RuntimeError("boom")

    x = sympy_bela.Symbol("x")
    with pytest.raises(RuntimeError, match="boom"):
        _ = (Bad(x) + 1).is_positive


class PickleMe(sympy_bela.Expr):
    is_commutative = True


def test_pickle():
    import pickle

    x = sympy_bela.Symbol("x")
    e = PickleMe(x) * 2 + x
    assert pickle.loads(pickle.dumps(e)) == e
    p = PickleMe(x)
    p.tag = 3
    q = pickle.loads(pickle.dumps(p))
    # As SymPy's: Basic.__getstate__ is None, so the new object has only
    # what its constructor sets (checked against SymPy 1.14).
    assert q == p and q is not p and not hasattr(q, "tag")

    class Stateful(sympy_bela.Expr):
        def __getstate__(self):
            return {"tag": self.tag}

    globals()["Stateful"] = Stateful
    Stateful.__qualname__ = "Stateful"
    s = Stateful(x)
    s.tag = 4
    assert pickle.loads(pickle.dumps(s)).tag == 4
