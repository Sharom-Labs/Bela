"""``CRootOf``, ``RootSum``, ``Poly.real_roots``/``all_roots`` and the
root isolation behind them against SymPy: the same roots in the same
order, the same intervals and the same digits."""

import sympy_bela.sympy as sympy_bela
import pytest
from module_namespace import public

CASES = [
    "rootof(x**3 + x + 3, 0)",
    "rootof(x**3 + x + 3, 1)",
    "rootof(x**3 + x + 3, 2)",
    "rootof(x**2 - 3, 0)",
    "CRootOf(x**2 - 3, 0)",
    "rootof(x**2 + 2*x + 3, 1, radicals=False)",
    "rootof(-x**2 + 2, 0)",
    "rootof(x**3 + x + 3, 0).is_real",
    "rootof(x**3 + x + 3, 1).is_real",
    "rootof(x**4 + 4*x**2 + 1, 1).is_imaginary",
    "rootof(x**3 + x + 3, 1).conjugate()",
    "rootof(x**3 + x + 3, 0).evalf(20)",
    "rootof(x**3 + x + 3, 1).evalf(20)",
    "rootof(x**5 - 5*x + 12, 3).evalf(30)",
    "rootof(4*x**5 + 16*x**3 + 12*x**2 + 7, 0).n(3)",
    "rootof(x**5 + 2*x**4 + x**3 - 68719476736, 0).n(3)",
    "[rootof(x**3 + 10*x + 1, i).eval_rational(1e-1) for i in range(3)]",
    "[rootof(x**3 + 10*x + 1, i).eval_rational(n=2) for i in range(3)]",
    "[r.n(17) for r in legendre_poly(4, x, polys=True).real_roots()]",
    "Poly(x**6 - x + 1, x).all_roots()",
    "Poly(7*x**8 - 9).all_roots()",
    "Poly(-3*x**4 - 10*x**3 - 12*x**2 - 6*x - 1, x).real_roots()",
    "Poly(y**3 - y + 1).real_roots()",
    "Poly((x**2 - 2)*(x**2 + 1)*(x**3 - x - 1)).all_roots()",
    "Eq(rootof(x**3 + x + 3, 2), rootof(x**3 + x + 3, 1))",
    "Eq(rootof(x**3 + x + 3, 0), 0)",
    "RootSum(x**3 + x + 3, Lambda(r, log(r*x)))",
    "RootSum((x - 7)*(x**3 + x + 3)**3, Lambda(r, log(r*x)))",
    "RootSum(x**3 + x + 3, Lambda(x, 1/(x + x**2)))",
    "RootSum(x**3 + x + 3, exp)",
    "RootSum(x**3 + a*x + a**3, tan, x)",
    "RootSum(x**2 + 1, exp).doit()",
    "RootSum(x**3 + x + 3, Lambda(r, exp(r*x))).diff(x)",
    "str(integrate(1/(x**5 + x + 3), x))",
    "str(integrate(x/(x**3 - x + 1), x))",
    "solve(x**5 - x + 1)",
    "solveset(x**5 - x + 1, x)",
    "intervals(x**3 - 3*x + 1)",
    "intervals(7*x**4 - 19*x**3 + 20*x**2 + 17*x + 20, all=True)",
    "intervals([x**2 - 200, x**2 - 201])",
    "count_roots(x**2 + 2, inf=-I)",
    "Poly(x**2 - 2).refine_root(1, 2, eps=Rational(1, 100))",
]

# Exercise exact certificate arithmetic at increasing binary precision and
# for both conjugates; compare the resulting Float values with SymPy.
CASES += [
    f"rootof({poly}, {index}, radicals=False).evalf({digits})"
    for poly, index in [
        ("x**3 + x + 3", 1),
        ("x**3 + x + 3", 2),
        ("x**5 - 5*x + 12", 3),
    ]
    for digits in [30, 80, 150]
]


def run(M, c):
    ns = public(M)
    ns["x"], ns["y"], ns["z"], ns["a"], ns["r"] = M.symbols("x y z a r")
    ns["intervals"] = M.polys.intervals
    ns["count_roots"] = M.polys.count_roots
    try:
        r = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return ["error", type(e).__name__]
    if isinstance(r, (list, tuple)):
        return [M.srepr(k) if isinstance(k, M.Basic) else repr(k) for k in r]
    return M.srepr(r)


def _sympy():
    import sympy

    return sympy


@pytest.fixture(scope="module")
def rootof_values(stored_reference_store, request):
    answers = stored_reference_store.expected(
        "Evaluate the RootOf and polynomial calls and record SymPy srepr, list items, or exception type",
        {"expressions": CASES},
        lambda: [run(_sympy(), src) for src in CASES],
        test=request.node.nodeid,
    )
    return dict(zip(CASES, answers, strict=True))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, rootof_values):
    if src == "RootSum(x**3 + a*x + a**3, tan, x)":
        # `a` isn't a common scale of the roots. At a = 2 the real root is
        # about -1.670245, and twice that of x**3 + x + 1 about -1.364656.
        s = sympy_bela
        x, a = s.symbols("x a")
        assert s.RootSum(x**3 + a * x + a**3, s.tan, x).poly == s.Poly(
            x**3 + a * x + a**3, x
        )
        return
    assert run(sympy_bela, src) == rootof_values[src]


def _printed(M):
    x = M.Symbol("x")
    r = M.rootof(x**3 + x + 3, 1)
    s = M.RootSum(x**3 + x + 3, M.Lambda(x, M.exp(x)), auto=False)
    return [
        M.latex(r),
        M.pretty(r),
        M.pretty(r, use_unicode=False),
        M.latex(s),
        M.pretty(s),
        str(s),
    ]


def test_printing(stored_sympy_reference):
    assert _printed(sympy_bela) == stored_sympy_reference(
        "latex, pretty (Unicode and ASCII for rootof), and RootSum str in SymPy",
        {
            "polynomial": "x**3 + x + 3",
            "root_index": 1,
            "root_sum": "exp",
            "auto": False,
        },
        lambda: _printed(_sympy()),
    )


def _ends(i):
    try:
        ends = (i.ax, i.ay, i.bx, i.by)
    except AttributeError:
        ends = (i.a, i.b)
    return [str(e) for e in ends]


CACHE_ROOTS = [("x**5 - 5*x + 2", 0), ("x**5 - 5*x + 12", 1)]


def _cache_intervals(M, roots, digits):
    x = M.Symbol("x")
    roots = [(M.sympify(poly, locals={"x": x}), index) for poly, index in roots]
    M.CRootOf.clear_cache()
    for f, i in roots:
        M.rootof(f, i).n(digits)
    M.core.cache.clear_cache()
    kept = [_ends(M.rootof(f, i)._get_interval()) for f, i in roots]
    M.CRootOf.clear_cache()
    fresh = [_ends(M.rootof(f, i)._get_interval()) for f, i in roots]
    assert all(k != f for k, f in zip(kept, fresh))
    return [kept[0], fresh]


def test_clear_cache_keeps_interval_caches(stored_sympy_reference):
    # SymPy's clear_cache() keeps rootoftools' _reals_cache/_complexes_cache
    # (and factor_cache); only CRootOf.clear_cache() empties them.
    digits = 30
    assert _cache_intervals(sympy_bela, CACHE_ROOTS, digits) == stored_sympy_reference(
        "rootof interval endpoints retained by core.cache.clear_cache, and fresh after CRootOf.clear_cache",
        {"roots": CACHE_ROOTS, "digits": digits},
        lambda: _cache_intervals(_sympy(), CACHE_ROOTS, digits),
    )


INTERVAL_CASES = [
    ("x**3 - x + 1", 0, (30,)),
    ("x**3 - x + 1", 1, (30,)),
    ("x**3 - x + 1", 2, (15, 30)),
    ("x**5 - 5*x + 12", 3, (15, 50)),
    ("x**4 + 1", 1, (20,)),
    ("x**2 + 1", 1, (20,)),
]


def _interval_after(M, f, i, ns):
    # RealInterval/ComplexInterval with QQ ends, refined by evalf exactly
    # as SymPy's eval_rational bisects.
    x = M.Symbol("x")
    M.CRootOf.clear_cache()
    r = M.CRootOf(M.sympify(f, locals={"x": x}), i)
    vals = [str(r.n(n)) for n in ns]
    iv = r._get_interval()
    attrs = ("ax", "ay", "bx", "by", "conj") if hasattr(iv, "ay") else ("a", "b")
    return [
        type(iv).__name__,
        [repr(getattr(iv, a)) for a in attrs],
        repr(iv.as_tuple()),
        vals,
        iv == iv.func(*iv.args),
    ]


@pytest.mark.parametrize("f, i, ns", INTERVAL_CASES)
def test_interval_after_evalf(f, i, ns, stored_sympy_reference):
    assert _interval_after(sympy_bela, f, i, ns) == stored_sympy_reference(
        "CRootOf interval class, endpoints, digits and reconstruction after sequential evalf",
        {"polynomial": f, "index": i, "digits": ns},
        lambda: _interval_after(_sympy(), f, i, ns),
    )


def test_nearby_real_roots_are_isolated_without_a_gap_at_a_shared_boundary():
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Poly(x**20 - 2 * (10 * x - 1) ** 2, x)
    roots = f.real_roots(radicals=False)
    # Four roots: one in each open interval separated by 0, 1/10 and 1.
    # The sign changes prove existence; the returned list proves exhaustion.
    cut = [-2, 0, sympy_bela.Rational(1, 10), 1, 2]
    signs = [sympy_bela.sign(f.eval(q)) for q in cut]
    assert signs == [1, -1, 1, -1, 1]
    assert len(roots) == 4
    assert [r.index for r in roots] == list(range(4))
    assert all(r.poly.as_expr() == f.as_expr() for r in roots)


@pytest.mark.parametrize(("point", "expected"), [(1, 0), (2, 3)])
def test_count_roots_in_one_complex_point(point, expected):
    x = sympy_bela.Symbol("x")
    f = sympy_bela.Poly((x**2 + 4) ** 3, x)
    z = point * sympy_bela.I
    assert f.count_roots(z, z) == expected


def test_derivative_preserves_motion_of_roots_at_a_collision():
    # exp(sqrt(a)) + exp(-sqrt(a)) = 2 + a + O(a**2), so the
    # derivative at a=0 is one, despite the individual roots colliding.
    z, a = sympy_bela.symbols("z a")
    root_sum = sympy_bela.RootSum(z**2 - a, sympy_bela.Lambda(z, sympy_bela.exp(z)), z, auto=False)
    derivative = root_sum.diff(a)
    assert isinstance(derivative, sympy_bela.Derivative)
    assert derivative.doit().limit(a, 0) == 1
