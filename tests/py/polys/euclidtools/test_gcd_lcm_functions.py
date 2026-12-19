"""``gcd``, ``lcm``, ``gcd_list`` and ``lcm_list`` (natively dispatched):
polys and the ``polys``/``modulus``/``domain`` options, numbers and number
domains, the algebraic shortcut, sequences and the errors, compared with
SymPy (results by ``srepr``, errors by name)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from hypothesis import given
from hypothesis import strategies as st
from module_namespace import public
from sympy_bela.sympy import QQ, ZZ
from sympy_bela.sympy.polys import euclidtools as eu
from sympy_bela.sympy.polys.euclidtools import dup_inner_subresultants, dup_zz_heu_gcd

CASES = [
    # pairs of expressions and polys
    "gcd(x**2 - 1, x**2 - 3*x + 2)",
    "lcm(x**2 - 1, x**2 - 3*x + 2)",
    "gcd(Poly(x**2 - 1, x), Poly(x**2 - 3*x + 2, x))",
    "lcm(Poly(x**2 - 1, x), Poly(x**2 - 3*x + 2, x))",
    "gcd(Poly(x**2 - 1, x), x - 1)",
    "lcm(x - 1, Poly(x**2 - 1, x))",
    "gcd(Poly(x*y - y, x, y), Poly(x**2 - 1, x))",
    "gcd(x**2 - 1, x - 1, polys=True)",
    "lcm(x**2 - 1, x - 1, polys=True)",
    "gcd(Poly(x**2 - 1, x), Poly(x - 1, x), polys=False)",
    "gcd(x**2 + 1, x + 1, modulus=2)",
    "lcm(x**2 + 1, x + 1, modulus=2)",
    "gcd(2*x**2 - 2, 4*x - 4, domain=QQ)",
    "gcd(2*x**2 - 2, 4*x - 4, domain=ZZ)",
    "gcd(Poly(4, x), Poly(6, x))",
    "gcd(4, 6, polys=True)",
    "gcd(4, 6, domain=ZZ)",
    "lcm(4, 6, polys=True)",
    "gcd(x**2 - y**2, x - y, x)",
    "gcd(x**2 - y**2, x - y, x, y)",
    "gcd(4, 6)",
    "lcm(4, 6)",
    "gcd(Rational(2, 3), Rational(4, 9))",
    "lcm(Rational(1, 2), Rational(3, 4))",
    "lcm(Poly(Rational(1, 2), x), Rational(3, 4))",
    "gcd(sqrt(2), 2*sqrt(2))",
    "lcm(sqrt(2), 2*sqrt(2))",
    "gcd(2.0, 4.0)",
    "gcd(x)",
    "lcm(x)",
    "gcd(x, None)",
    # sequences
    "gcd([])",
    "lcm([])",
    "gcd([4, 6, 8])",
    "lcm([4, 6, 8])",
    "gcd([(1 + sqrt(2))**2, 3 + 2*sqrt(2)])",
    "gcd([Rational(1, 2), Rational(3, 4)])",
    "lcm([Rational(1, 2), Rational(3, 4)])",
    "gcd([2.0, 4.0, 6.0])",
    "lcm([Rational(1, 2), 2])",
    "gcd([Rational(1, 2), 2])",
    "gcd([(1 + sqrt(2))*(1 - sqrt(2)), 2])",
    "lcm([2*(x + 1) - 2*x, 3])",
    "lcm([2.0, 3.0])",
    "gcd([2 + 2*I, 4*I])",
    "gcd([sqrt(2), 2*sqrt(2), 3*sqrt(2)])",
    "lcm([sqrt(2), 2*sqrt(2), 3*sqrt(2)])",
    "gcd([sqrt(2), sqrt(3)])",
    "gcd([x**2 - 1, x**2 - 3*x + 2, x - 1])",
    "lcm([x**2 - 1, x**2 - 3*x + 2, x - 1])",
    "gcd([x**2 - 1, 1, x - 1])",
    "gcd([x*y, x**2], x)",
    "gcd([x*y, x**2], x, y)",
    "lcm([x*y, x**2], x)",
    "gcd([x**2 - 1, x - 1], polys=True)",
    "lcm([x**2 - 1, x - 1], polys=True)",
    "gcd([Poly(x**2 - 1, x), Poly(x - 1, x)], x)",
    "lcm([Poly(x**2 - 1, x), Poly(x - 1, x)], x)",
    "gcd([x**2 + 1, x + 1], modulus=2)",
    "gcd_list([])",
    "lcm_list([])",
    "gcd_list([], x)",
    "lcm_list([], x)",
    "gcd_list([], x, polys=True)",
    "lcm_list([], x, polys=True)",
    "gcd_list([], polys=True)",
    "lcm_list([], polys=True)",
    "gcd_list([x**2 - 1, x - 1])",
    "lcm_list([x**2 - 1, x - 1])",
    "gcd_list([4, 6], x)",
    "gcd_list((x**2 - 1 for _ in range(2)))",
    "gcd_list([x, y], z)",
    "gcd_list([x**2 - 1, x - 1], x, polys=True)",
    # every option of parallel_poly_from_expr (not only the flag polys)
    "gcd_list([x**2 - 1, x - 1], order='lex')",
    "lcm_list([x**2 - 1, x - 1], x, order='lex')",
    "gcd(x**2 - 1, x - 1, order='lex')",
    "gcd(x**2 - 1, x - 1, auto=True)",
    "gcd_list([x**2 - 1, x - 1], frac=True)",
    "gcd(Poly(x**2 - 1, x), Poly(x - 1, x), x, y)",
    "gcd(Poly(x**2 - 1, x), Poly(x - 1, x, y))",
    "lcm_list([], x, y, polys=True)",
    "gcd_list([x*y, y**2], x, y, polys=True)",
    "gcd_list([x**2 - 1, x - 1], x, field=True)",
    "gcd_list([2*x, 4*x], x, domain=QQ)",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), z=M.Symbol("z"))
    try:
        v = eval(src, ns)
        if isinstance(v, M.Poly):
            return str(v)
        return M.srepr(v) if isinstance(v, M.Basic) else f"{type(v).__name__} {v!r}"
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


# Dense-level dmp_gcd/dmp_ff_lcm/dmp_content/dmp_primitive on raw, bool and
# zero leading coefficients, malformed trees and negative levels.
def cofactor_outcome(module, op, leading, depth, parsed):
    k = (
        importlib.import_module(
            module.__name__ + ".polys.polyoptions"
        ).Domain.preprocess("QQ")
        if parsed
        else module.QQ
    )
    f, g = [leading, 2], [3]
    for _ in range(depth):
        f, g = [f], [g]
    if op in ("dmp_content", "dmp_primitive"):
        args = ([f, g], depth + 1, k)
    else:
        args = (f, g, depth, k)
    try:
        result = getattr(
            importlib.import_module(module.__name__ + ".polys.euclidtools"), op
        )(*args)
        return "ok", repr(result)
    except BaseException as error:  # noqa: BLE001 - native panics are failures too
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "op", ["dmp_content", "dmp_primitive", "dmp_gcd", "dmp_ff_lcm"]
)
@pytest.mark.parametrize("leading", [False, 0, True, 1, 2])
@pytest.mark.parametrize("depth", [0, 1, 2])
@pytest.mark.parametrize("parsed", [False, True], ids=["singleton", "preprocessed"])
def test_cofactor_source_failure_is_not_discarded(op, leading, depth, parsed):
    assert cofactor_outcome(sympy_bela, op, leading, depth, parsed) == cofactor_outcome(
        sympy, op, leading, depth, parsed
    )


def dense_signature(value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, tuple(map(dense_signature, value))
    name = type(value).__name__
    if "ModularInteger" in name:
        name = "ModularInteger"
    return name, repr(value)


def dense_outcome(module, op, f, g, level, domain):
    k = module.GF(5) if domain == "GF" else getattr(module, domain)
    try:
        result = getattr(
            importlib.import_module(module.__name__ + ".polys.euclidtools"), op
        )(f, g, level, k)
        return "ok", dense_signature(result)
    except BaseException as error:  # noqa: BLE001 - native panics must fail parity
        return type(error).__name__, str(error)


@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize(
    "op,f,g,level",
    [
        ("dmp_gcd", [[1], [2]], [[3]], 0),
        ("dmp_ff_lcm", [[5], [2]], [[3]], 4),
    ],
)
def test_original_source_witnesses(op, f, g, level, domain):
    assert dense_outcome(sympy_bela, op, f, g, level, domain) == dense_outcome(
        sympy, op, f, g, level, domain
    )


@pytest.mark.parametrize("op", ["dmp_gcd", "dmp_ff_lcm"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize(
    "f,g,level",
    [
        ([4, 0, -4], [2, -2], 0),
        ([[1, 0], [1]], [[1, 0]], 1),
        ([], [1, 1], 0),
        ([[]], [[1], [1]], 1),
    ],
)
def test_canonical_controls(op, domain, f, g, level):
    def coefficients(poly, u, k):
        return (
            [k(x) for x in poly] if not u else [coefficients(x, u - 1, k) for x in poly]
        )

    results = []
    for module in (sympy_bela, sympy):
        k = module.GF(5) if domain == "GF" else getattr(module, domain)
        results.append(
            dense_outcome(
                module,
                op,
                coefficients(f, level, k),
                coefficients(g, level, k),
                level,
                domain,
            )
        )
    assert results[0] == results[1]


@pytest.mark.parametrize("op", ["dmp_gcd", "dmp_ff_lcm"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize("level", [-1, -3])
def test_negative_levels_preserve_source_reads(op, domain, level):
    args = (op, [4, 0, 0], [2, -2], level, domain)
    assert dense_outcome(sympy_bela, *args) == dense_outcome(sympy, *args)


def test_trivial_gcd_and_subresultants_keep_input_shape():
    f = (2, 4)
    assert dup_zz_heu_gcd((), f, ZZ) == (f, [], [1])
    assert dup_zz_heu_gcd((-2, -4), (), ZZ) == ([2, 4], [-1], [])
    assert dup_inner_subresultants([], f, ZZ) == ([f], [1])
    assert dup_inner_subresultants(f, [], ZZ) == ([f], [1])
    assert dup_inner_subresultants((), (), ZZ) == ([], [])


@given(st.integers(-8, 8))
def test_monic_gcd_with_zero_preserves_the_input_sequence(constant):
    polynomial = (1, constant)
    for left, right in [(polynomial, ()), ((), polynomial)]:
        cofactors = ([1], []) if left else ([], [1])
        assert eu.dup_gcd(left, right, ZZ) == polynomial
        assert eu.dup_rr_prs_gcd(left, right, ZZ) == (polynomial, *cofactors)
        assert eu.dup_ff_prs_gcd(left, right, QQ) == (polynomial, *cofactors)
    assert eu.dup_half_gcdex((), polynomial, QQ) == ([], polynomial)


def test_prs_retains_original_rows_and_only_allocates_new_remainders():
    f, g = (1, 0, 1), (1, -1)
    assert eu.dup_primitive_prs(f, g, ZZ) == [f, g, [1]]
    assert eu.dup_prs_resultant(g, f, ZZ) == (2, [f, g, [2]])
    assert eu.dup_subresultants((), g, ZZ) == [g]


def prs_gcd_outcome(lib, name, f, g, domain):
    module = importlib.import_module(lib.__name__ + ".polys.euclidtools")
    k = getattr(lib, domain)
    # Floating-domain algorithms require their own coefficient dtype; raw
    # Python integers there exercise a different conversion/error contract.
    if domain == "RR":
        f = type(f)(k(c) for c in f)
        g = type(g)(k(c) for c in g)
    try:
        result = getattr(module, name)(f, g, k)
        return str(result), [type(item).__name__ for item in result]
    except Exception as error:  # noqa: BLE001 - source exception comparison
        return type(error).__name__, str(error)


@pytest.mark.parametrize("name", ["dup_euclidean_prs", "dup_inner_gcd"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "RR"])
@pytest.mark.parametrize(
    "f,g",
    [
        ((), ()),
        ((), (1, 2)),
        ((1, 2), ()),
        ([], (2, 4)),
        ((-1, 2), []),
        ((1, 0, -1), (1, -1)),
        ([1, 0, -1], [1, -1]),
    ],
)
def test_container_types_match_live_source(name, domain, f, g):
    assert prs_gcd_outcome(sympy_bela, name, f, g, domain) == prs_gcd_outcome(
        sympy, name, f, g, domain
    )
