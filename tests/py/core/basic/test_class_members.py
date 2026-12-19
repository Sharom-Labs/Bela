"""Public members that SymPy's classes have, compared with SymPy: the Basic
and Expr conveniences, Boolean.binary_symbols, Function.is_singular, the
domain flags, the matrix aliases and the class bases."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _ns(m):
    x, y, k = m.symbols("x y k")
    return {"m": m, "x": x, "y": y, "k": k, "S": m.S}


def _norm(v):
    """A set as its sorted strings (the two libraries hash differently)."""
    if isinstance(v, (set, frozenset)):
        return sorted(map(str, v))
    return str(v)


CASES = [
    "m.Tuple(x, 1).is_comparable",
    "m.Tuple(x, 1).count_ops()",
    "m.Tuple(x, 2).has_free(x)",
    "m.Tuple(x, 2).has_xfree({x})",
    "m.Tuple(x, 1).as_content_primitive()",
    "m.Tuple(x, 1).simplify()",
    "m.Abs(x).refine(m.Q.positive(x))",
    "m.factorial(k).is_hypergeometric(k)",
    "m.Piecewise((k, k > 0), (1, True)).is_hypergeometric(k)",
    "(x*y).as_coefficient(x)",
    "(2*x).as_coefficient(y)",
    "(x + y).as_expr()",
    "((x*y)**2).separate()",
    "(x**2 + 1).invert(x**3, x)",
    "m.Integer(3).invert(7)",
    "m.sin(x).dir(x, 1)",
    "(x**2 + 3*x).taylor_term(1, x)",
    "(x**2*y + 3*x - 2*m.I*y + m.Symbol('A', commutative=False)*x + m.pi).as_terms()",
    "(x**m.Rational(3, 2) + 1/x).as_terms()",
    "m.Integer(3).as_terms()",
    "x.binary_symbols",
    "m.Eq(x, m.true).binary_symbols",
    "(x & m.Eq(y, m.false)).binary_symbols",
    "(x < 1).binary_symbols",
    "m.Ne(m.false, y).binary_symbols",
    "m.sin.is_singular(x)",
    "m.sin.is_singular(m.oo)",
    "m.log.is_singular(S.Zero)",
    "m.Abs.is_singular(x)",
    "m.atan.is_singular(m.I)",
    "m.LambertW.is_singular(-1/m.E)",
    "m.Function('f').is_singular(x)",
    "m.sin.unbranched",
    "m.And.make_args(m.And(x, y))",
    "m.Max.make_args(m.Max(x, y))",
    "m.And(x, y).is_Function",
    "m.And.nargs",
    "m.Matrix([[1, 2], [3, 4]]).cofactorMatrix()",
    "m.Matrix([[1, 2], [3, 4]]).minorEntry(0, 0)",
    "m.Matrix([[1, 2], [3, 4]]).det_LU_decomposition()",
    "m.Matrix([[1, 2], [3, 4]]).permuteBkwd([[0, 1]])",
    "m.ImmutableMatrix([[x, x**2]]).integrate(x)",
    "m.Matrix([[m.sin(x)/x]]).limit(x, 0)",
    "m.Interval(0, 1).is_EmptySet",
    "m.S.EmptySet.is_EmptySet",
]


@pytest.mark.parametrize("src", CASES)
def test_member_as_sympy(src):
    def run(m):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            return eval(src, _ns(m))

    assert _norm(run(sympy_bela)) == _norm(run(sympy))


def test_expr_free_symbols_as_sympy():
    def run(m):
        x, y = m.symbols("x y")
        with warnings.catch_warnings(record=True) as w:
            warnings.simplefilter("always")
            out = [
                (x + 2 * y).expr_free_symbols,
                m.Tuple(x).expr_free_symbols,
                m.Subs(x * y, x, 2).expr_free_symbols,
            ]
        return [_norm(s) for s in out], bool(w) and type(w[0].message).__name__

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("dom", ["ZZ", "QQ", "RR", "ZZ_I", "EX"])
def test_domain_flags_as_sympy(dom):
    flags = [
        n
        for n in dir(sympy.polys.domains.domain.Domain)
        if n.startswith(("is_", "has_"))
    ]
    flags = [n for n in flags if not callable(getattr(sympy.ZZ, n))]

    def run(m):
        d = getattr(m.polys.domains, dom)
        return {n: getattr(d, n) for n in flags}

    assert run(sympy_bela) == run(sympy)
    assert all(hasattr(sympy_bela.polys.domains.domain.Domain, n) for n in flags)


@pytest.mark.parametrize(
    "path",
    [
        "Max",
        "And",
        "Or",
        "Not",
        "Union",
        "sec",
        "csch",
        "Matrix",
        "ImmutableMatrix",
        "SparseMatrix",
        "MutableSparseNDimArray",
        "IndexedBase",
    ],
)
def test_bases_as_sympy(path):
    def names(m):
        return [
            c.__name__
            for c in getattr(m, path).__mro__
            if not c.__name__.startswith("_")
        ]

    ours = [n for n in names(sympy_bela) if n != "Base"]
    assert ours == names(sympy)
