"""Unification against SymPy's ``sympy.unify``: the generic unifier on
``Compound`` trees (associative and commutative matching, conditional
variables, the order results come in), the regroupings it tries, the
expression interface (``deconstruct``, ``construct``, ``unify``) and
rewrite rules. Each case runs against both packages; results are compared
in order, expressions by ``srepr``."""

import importlib
import re
import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def lib(pkg):
    name = pkg.__name__
    ns = {
        m: importlib.import_module(f"{name}.unify.{m}")
        for m in ("core", "usympy", "rewrite")
    }
    for n in (
        "Basic",
        "S",
        "Add",
        "Mul",
        "Pow",
        "srepr",
        "sin",
        "cos",
        "FiniteSet",
        "Interval",
    ):
        ns[n] = getattr(pkg, n)
    ns["syms"] = pkg.symbols("a b c d p q x y z")
    return ns


def show(ns, v):
    """`v` comparable across the packages (dicts by item, in order)."""
    if isinstance(v, dict):
        return [(show(ns, k), show(ns, w)) for k, w in v.items()]
    if isinstance(v, (list, tuple)):
        return type(v)(show(ns, w) for w in v)
    if isinstance(v, ns["Basic"]):
        return ns["srepr"](v)
    if isinstance(
        v, (ns["core"].Compound, ns["core"].Variable, ns["core"].CondVariable)
    ):
        # Classes print with their module path, which differs.
        return re.sub(r"<class '[\w.]+\.(\w+)'>", r"\1", str(v))
    return v


def case_core(ns):
    core = ns["core"]
    C, V, CV = core.Compound, core.Variable, core.CondVariable
    w, x, y, z = map(V, "wxyz")

    def assoc(t):
        return isinstance(t, C) and t.op in ("Add", "Mul", "CAdd", "CMul")

    def comm(t):
        return isinstance(t, C) and t.op in ("CAdd", "CMul")

    def u(a, b, s=None):
        return list(
            core.unify(a, b, s or {}, is_associative=assoc, is_commutative=comm)
        )

    even = CV("e", lambda v: v % 2 == 0)
    return [
        u("a", x),
        u("a", x, {x: 10}),
        u((w, x), (y, z)),
        u(x, ("a", "b")),
        u(("a", "b"), (x, x)),
        u(("a", ("b", "c")), ("a", (x, y))),
        u(C("Add", ("a", "b", "c")), C("Add", ("a", x, y))),
        u(C("Add", (1, 2, 3)), C("Add", (x, y))),
        u(C("CAdd", (1, 2, 3)), C("CAdd", (x, y))),
        u(C("CAdd", (1, 2, 3, 4)), C("CAdd", (x, y, z))),
        u(C("CAdd", (1, 2)), C("CAdd", (x, even))),
        u(C("CMul", (x, C("CAdd", (1, y)))), C("CMul", (2, C("CAdd", (3, 1))))),
        u(C(x, (1, 2)), C("f", (y, 2))),
        u(x, (x,)),
        list(core.unify(V("x"), "foo")),
        sorted(map(str, core.allcombinations((1, 2, 3), ("a", "b"), "associative"))),
        list(core.allcombinations((1, 2, 3), ("a", "b"), "commutative")),
        list(core.allcombinations([1, 2], [1, 2], "commutative")),
        [str(C("f", (1, x))), str(even), C("f", (1,)) == C("f", (1,)), V(1) == V(1.0)],
        [core.occur_check(x, (1, (x,))), core.is_args([1]), core.unpack(C("f", (5,)))],
    ]


def case_usympy(ns):
    us, B, S, Add, Mul = ns["usympy"], ns["Basic"], ns["S"], ns["Add"], ns["Mul"]
    a, b, c, d, p, q, x, y, z = ns["syms"]
    sin, cos, FiniteSet, Interval = (
        ns["sin"],
        ns["cos"],
        ns["FiniteSet"],
        ns["Interval"],
    )

    def u(e, pat, vs, s=None):
        return list(us.unify(e, pat, s or {}, variables=vs))

    return [
        us.deconstruct(Add(1, x, evaluate=False), variables=(x,)),
        us.deconstruct(B(S(1), B(S(2)), S(3))),
        us.construct(us.deconstruct(x + 2 * y)),
        us.rebuild(B.__new__(Add, S(1), S(2), x)),
        u(B(S(1), S(2), S(3)), B(a, b, c), (a, b, c)),
        u(B(S(1), S(2)), B(a, b), (a, b), {a: 5}),
        u(Add(1, 2, 3, evaluate=False), Add(a, b, c, evaluate=False), (a, b, c)),
        u(Add(1, 2, 3, evaluate=False), Add(a, c, evaluate=False), (a, c)),
        u(sin(x) + cos(x) ** 2, sin(p) + cos(p) ** 2, (p, q)),
        u(FiniteSet(a, b, c), FiniteSet(x, y), (x, y)),
        u(FiniteSet(B(S(1), x), y, B(x, z)), FiniteSet(a, B(x, b)), (a, b)),
        u((z > 0) & (d < 3), ns["sympy_and"](x, y), (x, y)),
        u(
            Interval(0, 1) + Interval(10, 11),
            Interval(0, 1) + Interval(12, 13),
            (Interval(12, 13),),
        ),
        u(x * y * 2, p * q, (p, q)),
        u(x**2 + y**3, p**2 + q**3, (p, q)),
        next(
            iter(
                us.unify(
                    sin(3) * sin(4) * sin(5) + 4 * cos(3) * cos(4),
                    a * cos(b) * cos(c) + d * sin(b) * sin(c),
                    variables=(a, b, c, d),
                )
            )
        ),
        [
            us.is_commutative(us.deconstruct(x * y)),
            us.is_commutative(us.deconstruct(x**y)),
        ],
        [us.is_associative(us.deconstruct(x + y)), us.sympy_associative(Mul)],
    ]


def case_rewrite(ns):
    rr, B, S = ns["rewrite"].rewriterule, ns["Basic"], ns["S"]
    _, _, _, _, p, q, x, y, _ = ns["syms"]
    sin = ns["sin"]
    return [
        list(rr(B(p, S(1)), B(p, S(2)), variables=(p,))(B(S(3), S(1)))),
        list(rr(p**2, p**3, variables=(p,))(x**2)),
        list(rr(p**2 + q**3, (p * q) ** 4, (p, q))(x**2 + y**3)),
        list(rr(sin(p) ** 2 + sin(p) ** 2, S(1), (p, q))(sin(x) ** 2 + sin(x) ** 2)),
        list(rr(p, p + 1, [p], lambda v: v < 10)(S(15))),
        list(rr(p, p + 1, [p], lambda v: v < 10)(S(5))),
        list(
            rr(p + q, p**q, [p, q], lambda v, w: v.is_integer)(
                x + ns["Symbol_int"]("n")
            )
        ),
    ]


@pytest.mark.parametrize(
    "case", [case_core, case_usympy, case_rewrite], ids=lambda c: c.__name__
)
def test_against_sympy(case):
    out = []
    for pkg in (sympy_bela, sympy):
        ns = lib(pkg)
        ns["sympy_and"] = pkg.And
        ns["Symbol_int"] = lambda n, pkg=pkg: pkg.Symbol(n, integer=True)
        out.append(show(ns, case(ns)))
    assert out[0] == out[1]


def test_laziness():
    """Matches come one at a time: a failing condition is only asked of
    the matches asked for."""
    from sympy_bela.sympy.unify.core import Compound, CondVariable, Variable, unify

    seen = []

    def valid(v):
        seen.append(v)
        return True

    pattern = Compound("CAdd", (Variable("x"), CondVariable("y", valid)))
    it = unify(
        Compound("CAdd", tuple(range(6))),
        pattern,
        {},
        is_associative=lambda t: True,
        is_commutative=lambda t: True,
    )
    next(it)
    assert len(seen) == 1


@pytest.mark.parametrize("as_c", [False, True])
def test_core_predicate_and_lazy_error_identity(as_c):
    from sympy_bela._sympy_bela import _native_call_as_c, _native_function
    from sympy_bela.sympy.unify.core import Compound, CondVariable

    error = RuntimeError("unifier sentinel")
    calls = []

    def valid(value):
        calls.append(value)
        raise error

    variable = CondVariable("x", valid)
    left = Compound("f", (variable,))
    right = Compound("f", (7,))
    name = "unify.core.unify"
    f = _native_function(name, sys.modules[__name__])
    result = _native_call_as_c(name, (left, right)) if as_c else f(left, right)
    assert calls == []
    with pytest.raises(RuntimeError) as caught:
        next(result)
    assert caught.value is error
    assert calls == [7]


def test_variables_none_error_is_deferred_and_stream_exhausts():
    from sympy_bela.sympy import Symbol
    from sympy_bela.sympy.unify.usympy import unify

    result = unify(Symbol("x"), Symbol("y"), variables=None)
    with pytest.raises(TypeError):
        next(result)
    assert list(result) == []


def test_unpack_retains_original_list_item():
    from sympy_bela.sympy.unify.core import Compound, unpack

    value = object()
    assert unpack(Compound("f", [value])) is value


def test_rewrite_condition_and_shared_kernel():
    from sympy_bela.sympy import Symbol
    from sympy_bela.sympy.unify.rewrite import rewriterule

    x, y = Symbol("x"), Symbol("y")
    seen = []

    def condition(value):
        seen.append(value)
        return True

    rule = rewriterule(x + 1, x + 2, (x,), condition)
    result = rule(y + 1)
    assert seen == []
    assert list(result) == [y + 2]
    assert seen == [y]
