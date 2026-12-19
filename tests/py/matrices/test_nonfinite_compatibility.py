"""Literal evidence and independent checks for nonfinite pipeline reconciliation.

Nonfinite root outputs are formal compatibility values, NOT certified spectra.
No reference-cache or timing expectations are changed by these tests.
"""

import json
from pathlib import Path

import pytest
import sympy
import sympy_bela.sympy as s
from module_namespace import public

EVIDENCE = json.loads(
    Path(__file__).with_name("nonfinite_compatibility_evidence.json").read_text()
)["cases"]


def replay(module, row):
    try:
        if row["kind"] in ("expression", "charpoly"):
            namespace = public(module)
            namespace.update({name: module.Symbol(name) for name in "xzpem"})
            result = eval(row["source"], namespace)
            value = (
                ["poly", str(result)]
                if row["kind"] == "charpoly"
                else module.srepr(result)
            )
        else:
            x = module.Symbol("x")
            cls = getattr(module, row.get("matrix_class", "Matrix"))
            a = cls([[0, 1, 0], [0, -1, module.lowergamma(2, x)], [-module.oo, -1, 0]])
            if row.get("extra") == "before":
                a = module.diag(-1, a)
            elif row.get("extra") == "after":
                a = module.diag(a, -1)
            multiple = row["multiple"]
            result = (
                a.eigenvals(multiple=multiple)
                if row["kind"] == "eigenvals"
                else module.roots(a.charpoly(), filter=row["filter"], multiple=multiple)
            )
            keys = result if multiple else result.keys()
            values = [[type(key) is int, module.srepr(key)] for key in keys]
            value = (
                [values, [] if multiple else list(result.values())]
                if row["kind"] == "eigenvals"
                else values
            )
        return {"ok": value}
    except Exception as error:  # noqa: BLE001 - literal class AND message
        return {"error": type(error).__name__, "message": str(error)}


@pytest.mark.parametrize("row", EVIDENCE, ids=lambda row: row["id"])
def test_all_original_literal_baselines_and_reviewed_outcomes(row):
    assert replay(sympy, row) == row["sympy114"]
    assert replay(s, row) == row["native_expected"]


@pytest.mark.parametrize(
    "matrix_class",
    [s.Matrix, s.ImmutableMatrix, s.SparseMatrix, s.ImmutableSparseMatrix],
)
@pytest.mark.parametrize("size", [1, 2, 3, 4])
def test_nan_eigensystems_are_rejected_before_elimination(matrix_class, size):
    a = matrix_class.diag(*range(1, size + 1))
    a = a.as_mutable()
    a[size - 1, size - 1] = s.nan
    a = matrix_class(a)
    for method in ("eigenvects", "diagonalize", "is_diagonalizable"):
        with pytest.raises(s.polys.polyerrors.PolynomialError) as error:
            getattr(a, method)()
        assert str(error.value) == "Cannot construct CRootOf object for nan"


def test_former_diagonal_bases_do_not_certify_an_eigenbasis():
    a = s.diag(s.nan, 1)
    # Earlier sort-only result: even the finite eigenvalue's e2 residual
    # contains NaN under actual matrix multiplication (0*NaN is undefined).
    e1, e2 = s.eye(2).columnspace()
    assert a * e2 - e2 == s.Matrix([s.nan, 0])
    assert a * e1 - e1 * s.nan == s.Matrix([s.nan, s.nan])
    # Complete master's EX fallback supplies [NaN, 1] for BOTH eigenvalues:
    # identical columns cannot be a basis, and the residual is not zero.
    bad = s.Matrix([s.nan, 1])
    assert a * bad - bad == s.Matrix([s.nan, s.nan])
    assert s.Matrix.hstack(bad, bad).det() is s.nan


@pytest.mark.parametrize("zero_power", [0, 1, 2])
def test_formal_coefficient_identity_before_nonfinite_specialization(zero_power):
    sign = 1
    x, t = s.symbols("x t")
    # Independent identity: x**k*(x + sign)*(x**2 + t). No NaN arithmetic
    # is used in this proof. Exact finite specializations also have full
    # root counts and zero residuals, including repeated roots at t=-1.
    expression = x**zero_power * (x + sign) * (x**2 + t)
    formal_roots = [-s.Integer(sign), s.sqrt(-t), -s.sqrt(-t)] + [s.S.Zero] * zero_power
    product = s.prod(x - root for root in formal_roots)
    assert s.expand(product - expression) == 0
    for finite_t in [-9, -4, -1, 2, 3]:
        f = s.Poly(expression.subs(t, finite_t), x)
        roots = s.roots(f)
        assert sum(roots.values()) == 3 + zero_power
        assert all(s.simplify(f.eval(root)) == 0 for root in roots)

    # Specialization occurs only AFTER the formal heuristic. Public
    # inference and the original coefficient slots stay EX and unchanged.
    coefficients = [1, sign, s.nan, sign * s.nan] + [0] * zero_power
    f = s.Poly.from_list(coefficients, x)
    assert f.domain == s.EX
    assert f.all_coeffs() == coefficients
    result = s.roots(f)
    assert [
        (type(key) is int, s.srepr(key), count) for key, count in result.items()
    ] == (
        [(True, str(-sign), 1), (False, "nan", 2)]
        + ([(False, "Integer(0)", zero_power)] if zero_power else [])
    )
    assert f.domain == s.EX
    assert f.all_coeffs() == coefficients


def test_no_missing_sign_relation_is_invented_after_nan_collapse():
    x, t = s.symbols("x t")
    # -NaN == NaN loses the sign BEFORE Poly stores its coefficients. There
    # is no x-1 factor in x**3-x**2+t*x+t: evaluations are 2*t and -2.
    formal = s.Poly.from_list([1, -1, t, t], x)
    assert formal.eval(1) == 2 * t
    assert formal.eval(-1) == -2
    invalid = s.Poly.from_list([1, -1, s.nan, s.nan], x)
    assert s.roots(invalid) == {s.nan: 3}
    # Infinity retains its sign. The same formal heuristic must really find
    # +1 here, rather than attach a literal flag based on the returned value.
    signed = s.Poly.from_list([1, -1, s.oo, -s.oo], x)
    result = s.roots(signed)
    assert type(next(iter(result))) is int
    assert result == {1: 1, -s.oo * s.I: 1, s.oo * s.I: 1}


def test_finite_spectra_still_satisfy_residual_and_basis_invariants():
    for seed in range(1, 8):
        p = s.Matrix([[1, seed], [0, 1]])
        diagonal = s.diag(seed, -seed)
        a = p * diagonal * p.inv()
        vectors = []
        for value, multiplicity, basis in a.eigenvects():
            assert multiplicity == 1
            for vector in basis:
                assert a * vector - value * vector == s.zeros(2, 1)
                vectors.append(vector)
        assert s.Matrix.hstack(*vectors).det() != 0
