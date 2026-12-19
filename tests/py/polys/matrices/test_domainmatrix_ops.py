"""DomainMatrix against SymPy on random matrices: elimination, determinants,
inverses, characteristic polynomials, normal forms and arithmetic (the
reprs of the results, or the exception's type)."""

import importlib
import inspect
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat
from sympy_bela.sympy import Integer, oo, symbols
from sympy_bela.sympy.polys.domains import EXRAW, ZZ
from sympy_bela.sympy.polys.matrices import DomainMatrix

DOMAINS = ["ZZ", "QQ", "GF(7)", "QQ_I", "QQ.algebraic_field(sqrt(2))"]

OPS = [
    "A.rref()",
    "A.rref(method='GJ')",
    "A.rref(method='FF')",
    "A.rref_den()",
    "A.rank()",
    "A.nullspace()",
    "A.rowspace()",
    "A.columnspace()",
    "A.transpose()",
    "A.lu()",
    "A.to_sparse()",
    "A.to_dense()",
    "A.to_field()",
    "A + B",
    "A - B",
    "A * 3",
    "A.neg()",
    "A.is_zero_matrix",
    "A.is_upper",
    "A.is_lower",
    "A.flat()",
    "A.to_list()",
    "A.to_dod()",
    "A.hstack(B)",
    "A.vstack(B)",
]

SQUARE_OPS = [
    "S.det()",
    "S.inv()",
    "S.inv_den()",
    "S.charpoly()",
    "S.adjugate()",
    "S.adj_det()",
    "S.lu_solve(T)",
    "S.solve_den(T)",
    "S.solve_den_charpoly(T)",
    "S ** 3",
    "S * S",
    "S.matmul(S)",
    "S.trace()",
    "S.is_diagonal",
    "S.fflu()",
    "S.content()",
    "S.primitive()",
    "S.charpoly_factor_list()",
    "S.minpoly()",
]

ZZ_OPS = [
    "hermite_normal_form(A)",
    "smith_normal_form(S)",
    "invariant_factors(S)",
    "S.lll()",
    "S.lll_transform()",
]


def _matrix(rng, m, n):
    return [[rng.randint(-4, 4) for _ in range(n)] for _ in range(m)]


def _cases():
    rng = random.Random(20261020)
    cases = []
    for k in DOMAINS:
        for _ in range(4):
            m, n = rng.randint(1, 4), rng.randint(1, 4)
            s = rng.randint(1, 4)
            cases.append(
                (
                    k,
                    _matrix(rng, m, n),
                    _matrix(rng, m, n),
                    _matrix(rng, s, s),
                    _matrix(rng, s, 1),
                )
            )
    return cases


def _run(mod, k, a, b, s, t, code):
    from_mod = importlib.import_module(mod.__name__ + ".polys.matrices.normalforms")
    dm = importlib.import_module(mod.__name__ + ".polys.matrices")
    domains = importlib.import_module(mod.__name__ + ".polys.domains")
    ns = {
        "sqrt": mod.sqrt,
        "QQ": mod.QQ,
        "ZZ": mod.ZZ,
        "QQ_I": mod.QQ_I,
        "GF": domains.GF,
        "hermite_normal_form": from_mod.hermite_normal_form,
        "smith_normal_form": from_mod.smith_normal_form,
        "invariant_factors": from_mod.invariant_factors,
    }
    try:
        K = eval(k, ns)
        DM = dm.DomainMatrix

        def mat(rows):
            return DM([[K(x) for x in r] for r in rows], (len(rows), len(rows[0])), K)

        ns.update(A=mat(a), B=mat(b), S=mat(s), T=mat(t))
        return repr(eval(code, ns))
    except Exception as e:  # noqa: BLE001 - the error is part of the result
        return type(e).__name__


@pytest.mark.parametrize(("k", "a", "b", "s", "t"), _cases())
def test_ops(k, a, b, s, t):
    ops = OPS + SQUARE_OPS + (ZZ_OPS if k == "ZZ" else [])
    for code in ops:
        assert _run(sympy_bela, k, a, b, s, t, code) == _run(sympy, k, a, b, s, t, code), (
            code
        )


SIGNATURE_NAMES = [
    "__new__",
    "__repr__",
    "__add__",
    "__sub__",
    "__neg__",
    "__pow__",
    "_unify_domain",
    "_unify_fmt",
    "unify",
    "applyfunc",
    "from_rep",
]


@pytest.mark.parametrize("name", SIGNATURE_NAMES)
def test_signature_matches_sympy(name):
    actual = importlib.import_module(
        "sympy_bela.sympy.polys.matrices.domainmatrix"
    ).DomainMatrix
    reference = importlib.import_module(
        "sympy.polys.matrices.domainmatrix"
    ).DomainMatrix
    assert str(inspect.signature(getattr(actual, name))) == str(
        inspect.signature(getattr(reference, name))
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_from_rep_rejects_non_rep(lib):
    module = importlib.import_module(lib.__name__ + ".polys.matrices.domainmatrix")
    with pytest.raises(TypeError, match="rep should be of type DDM or SDM"):
        module.DomainMatrix.from_rep(None)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_identity_and_existing_algebra(lib):
    module = importlib.import_module(lib.__name__ + ".polys.matrices.domainmatrix")
    cls = module.DomainMatrix
    matrix = cls([[1, 1], [0, 1]], (2, 2), lib.ZZ)
    assert matrix**1 is matrix
    assert matrix**True is matrix
    assert cls.__pow__(matrix, lib.Rational(1, 2)) is NotImplemented
    left, right = matrix.unify(matrix, fmt="dense")
    assert left is right is matrix
    assert (matrix + matrix).to_list() == [[2, 2], [0, 2]]
    assert (matrix - matrix).to_list() == [[0, 0], [0, 0]]
    assert (-matrix).to_list() == [[-1, -1], [0, -1]]
    assert (matrix**3).to_list() == [[1, 3], [0, 1]]
    sparse = matrix.to_sparse()
    dense, dense2 = matrix.unify(sparse, fmt="dense")
    assert dense.rep.fmt == dense2.rep.fmt == "dense"
    other = matrix.convert_to(lib.QQ)
    a, b = matrix.unify(other)
    assert a.domain == b.domain == lib.QQ
    assert a is not matrix
    assert b is not other
    token = object()

    class Child(cls):
        def add(self, other):
            return token

    child = Child.from_rep(module.DDM([[1]], (1, 1), lib.ZZ))
    assert child + child is token


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_subclass_and_row_ownership(lib):
    module = importlib.import_module(lib.__name__ + ".polys.matrices.domainmatrix")

    class Child(module.DomainMatrix):
        pass

    token = object()
    rows = [[token]]
    matrix = Child(rows, (1, 1), lib.ZZ)
    assert type(matrix) is Child
    assert matrix.rep[0][0] is token
    rows[0][0] = 9
    assert matrix.rep[0][0] is token
    for fmt in ("dense", "sparse"):
        result = Child([[1]], (1, 1), lib.ZZ, fmt=fmt)
        assert type(result) is Child
        assert result.rep.fmt == fmt
    with pytest.raises(TypeError, match="Use from_rep"):
        Child(module.DDM([[1]], (1, 1), lib.ZZ), (1, 1), lib.ZZ)


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_constructor_rejects_bad_rows(lib):
    module = importlib.import_module(lib.__name__ + ".polys.matrices.domainmatrix")
    with pytest.raises(
        TypeError, match="Input should be list-of-lists or dict-of-dicts"
    ):
        module.DomainMatrix(3, (1, 1), lib.ZZ)


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
@pytest.mark.parametrize("name", ["iter_values", "iter_items"])
def test_matrix_iterators(library, name):
    lib = import_compat(library)
    cls = importlib.import_module(library + ".polys.matrices.domainmatrix").DomainMatrix
    actual = cls([[lib.ZZ(0), lib.ZZ(2)]], (1, 2), lib.ZZ)
    assert list(getattr(actual, name)()) == (
        [2] if name == "iter_values" else [((0, 1), 2)]
    )


@pytest.mark.parametrize("value", [Integer(-13225), -oo, symbols("x")])
def test_raw_expression_matrix_entries(value):
    matrix = DomainMatrix([[value]], (1, 1), EXRAW)
    assert matrix.to_list_flat() == [value]


def test_sparse_projection_reads_live_storage():
    matrix = DomainMatrix([[ZZ(2)]], (1, 1), ZZ).to_sparse()
    matrix.rep[0][0] = ZZ(7)
    assert matrix.to_list_flat() == [ZZ(7)]


def test_integer_matrix_to_sympy_keeps_raw_entries():
    matrix = DomainMatrix([[ZZ(-13225)]], (1, 1), ZZ)
    assert matrix.to_sympy().to_list_flat() == [Integer(-13225)]


@pytest.mark.parametrize("name", ["__init__", "_supports_domain", "_get_flint_func"])
def test_dfm_signature(name):
    actual = importlib.import_module("sympy_bela.sympy.polys.matrices.dfm").DFM
    source = importlib.import_module("sympy.polys.matrices.dfm").DFM
    assert actual.__name__ == source.__name__
    assert str(inspect.signature(getattr(actual, name))) == str(
        inspect.signature(getattr(source, name))
    )


@pytest.mark.parametrize("lib", [sympy, sympy_bela], ids=lambda lib: lib.__name__)
def test_dfm_placeholder(lib):
    module = importlib.import_module(lib.__name__ + ".polys.matrices.dfm")
    assert module.DFM._supports_domain(lib.ZZ) is False
    assert module.DFM._supports_domain(object()) is False
    with pytest.raises(NotImplementedError, match="DFM requires GROUND_TYPES=flint."):
        module.DFM(1, unexpected=2)
    with pytest.raises(NotImplementedError, match="DFM requires GROUND_TYPES=flint."):
        module.DFM._get_flint_func(lib.ZZ)
