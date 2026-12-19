"""Live oracle coverage of native matrix distributions (without optional samplers)."""

import importlib
import inspect
import re
from types import SimpleNamespace

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

PRELUDE = """
from {M} import *
from {M}.matrices import MatrixSet
from {M}.stats import *
from {M}.stats.matrix_distributions import MatrixGammaDistribution, WishartDistribution, MatrixNormalDistribution, MatrixStudentTDistribution, MatrixPSpace
from {M}.stats.rv import RandomMatrixSymbol
x = Symbol('x')
a, b, nu = symbols('a b nu', positive=True)
n, m = symbols('n m', integer=True)
X = MatrixSymbol('X',2,2)
Y = MatrixSymbol('Y',1,2)
scale = ImmutableMatrix([[2,1],[1,2]])
G = MatrixGamma('G',a,b,scale)
W = Wishart('W',5,scale)
N = MatrixNormal('N',[[5,6]],[4],scale)
T = MatrixStudentT('T',2,[[5,6]],scale,[4])
"""
CASES = []
for rv, matrix, value in [
    ("G", "X", "[[1,0],[0,1]]"),
    ("W", "X", "[[1,0],[0,1]]"),
    ("N", "Y", "[[7,8]]"),
    ("T", "Y", "[[7,8]]"),
]:
    CASES += [
        rv,
        f"{rv}.shape",
        f"{rv}.as_explicit()",
        f"{rv}[0,0]",
        f"Matrix([{rv}])",
        f"{rv}.args",
        f"{rv}.pspace",
        f"{rv}.pspace.args",
        f"{rv}.pspace.value",
        f"{rv}.pspace.values",
        f"{rv}.pspace.domain",
        f"{rv}.pspace.domain.set",
        f"density({rv}).dimension",
        f"density({rv}).set",
        f"density({rv})({matrix})",
        f"density({rv})({matrix}).doit()",
        f"density({rv})({value})",
        f"density({rv})({value}).doit()",
        f"{rv}.pspace.compute_density({rv})",
        f"{rv}.pspace.compute_density(2*{rv})",
        f"density({rv})(x)",
        f"density({rv})(None)",
        f"density({rv})('###')",
        f"density({rv}).pdf({value})",
        f"density({rv})(Tuple(1,2))",
        f"density({rv})(2*{matrix})",
        f"density({rv}).func(*density({rv}).args)",
    ]
CASES += [
    'MatrixGamma("G",1,2,[[1,0],[0,1]])',
    'density(MatrixGamma("G",1,2,[[1,0],[0,1]]))(X)',
    'density(MatrixGamma("G",1,2,[[1,0],[0,1]]))(X).doit()',
    'density(Wishart("W",5,[[1,0],[0,1]]))(X)',
    'density(Wishart("W",5,[[1,0],[0,1]]))(X).doit()',
    'MatrixGamma("G",-1,2,[[1,0],[0,1]])',
    'MatrixGamma("G",1,-2,[[1,0],[0,1]])',
    'MatrixGamma("G",1,2,[[0,0],[0,0]])',
    'MatrixGamma("G",1,2,[[1,2,3]])',
    'Wishart("W",-1,scale)',
    'Wishart("W",2,[[0,0],[0,0]])',
    'MatrixNormal("N",[[1,2]],[1],[1])',
    'MatrixNormal("N",[[1,2]],scale,scale)',
    'MatrixStudentT("T",0,[[1,2]],scale,[1])',
    'MatrixStudentT("T",2,[[1,2]],[1],scale)',
    'MatrixNormal("N",MatrixSymbol("M",2,3),MatrixSymbol("U",2,2),MatrixSymbol("V",3,3))',
    'MatrixStudentT("T",nu,MatrixSymbol("M",2,3),MatrixSymbol("O",3,3),MatrixSymbol("S",2,2))',
    'MatrixPSpace("M",density(G),2.5,2)',
]
for domain in ["S.Reals", "S.Integers", "S.Complexes", "FiniteSet(1,2,3)"]:
    for shape in ["2,2", "n,m", "0,0"]:
        set_code = f"MatrixSet({shape},{domain})"
        CASES += [
            set_code,
            f"{set_code}.args",
            f"{set_code}.shape",
            f"{set_code}.set",
            f"{set_code}.kind",
            f"{set_code}.is_empty",
            f"{set_code}.func(*{set_code}.args)",
        ]
    for matrix in [
        "Matrix([[1,2],[3,4]])",
        "Matrix([[1,2],[I,4]])",
        "Matrix([[1,2]])",
        "ZeroMatrix(2,2)",
        "1",
    ]:
        CASES.append(f"MatrixSet(2,2,{domain}).contains({matrix})")
CASES += [
    "MatrixSet(2,-1,S.Reals)",
    "MatrixSet(2.5,2,S.Reals)",
    "MatrixSet(2,2,Tuple(1,2))",
    'MatrixSet(n,m,S.Reals).contains(MatrixSymbol("A",n,m))',
    'MatrixSet(n,m,S.Reals).contains(MatrixSymbol("A",n,n))',
]


def normalize(M, value):
    if isinstance(value, (set, frozenset)):
        return sorted(normalize(M, v) for v in value)
    if isinstance(value, (list, tuple)):
        return [normalize(M, v) for v in value]
    if hasattr(value, "args"):
        return re.sub(r", dummy_index=\d+", "", M.srepr(value))
    return repr(value)


def run(M, code):
    ns = {}
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102 - fixed test prelude
    try:
        value = eval(code, ns)
    except (ValueError, TypeError, AttributeError, NotImplementedError) as error:
        return type(error).__name__, str(error)
    return normalize(M, value)


@pytest.mark.parametrize("code", CASES)
def test_matrix_distributions_match_live_sympy(code):
    assert run(sympy_bela, code) == run(sympy, code)


def test_sample_matrix_numpy_signatures():
    ours = importlib.import_module("sympy_bela.sympy.stats.matrix_distributions").SampleMatrixNumpy
    oracle = importlib.import_module(
        "sympy.stats.matrix_distributions"
    ).SampleMatrixNumpy
    for name in ["__new__", "_sample_numpy"]:
        assert inspect.signature(getattr(ours, name)) == inspect.signature(
            getattr(oracle, name)
        )


@pytest.fixture(params=["sympy", "sympy_bela"])
def factory(request):
    return importlib.import_module(
        f"{request.param}.stats.matrix_distributions"
    ).SampleMatrixNumpy


def test_sample_matrix_numpy_lookup_errors(factory):
    marker = RuntimeError("original hash error")

    class Name:
        def __hash__(self):
            raise marker

    class Dist:
        @property
        def __class__(self):
            return SimpleNamespace(__name__=Name())

    with pytest.raises(RuntimeError) as exc:
        factory(Dist(), ())
    assert exc.value is marker

    class Unhashable:
        @property
        def __class__(self):
            return SimpleNamespace(__name__=[])

    with pytest.raises(TypeError, match="unhashable type: 'list'"):
        factory(Unhashable(), ())
    with pytest.raises(TypeError):
        factory()
    with pytest.raises(TypeError):
        factory(1)
