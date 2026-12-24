"""LU zero-predicate protocol, compared directly with independent SymPy 1.14."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def describe(lib, value):
    if isinstance(value, (tuple, list)):
        return (type(value).__name__, tuple(describe(lib, v) for v in value))
    if getattr(value, "is_Matrix", False):
        return (type(value).__name__, value.shape, tuple(lib.srepr(v) for v in value))
    return repr(value)


def evaluate(lib, matrix, rhs, method, predicate, immutable):
    x = lib.Symbol("x")

    def zero(e):
        if predicate == "raise":
            raise ValueError("user callback error", 17)
        if predicate == "unknown":
            return None
        if predicate == "expand":
            return e.expand().is_zero
        if predicate == "bool":
            return lib.S.true if e.is_zero else lib.S.false
        if predicate == "zero":
            return 0
        if predicate == "list":
            return []
        if predicate == "true":
            return True
        if predicate == "symbol":
            return x
        return e.is_zero

    cls = lib.ImmutableMatrix if immutable else lib.Matrix
    a = cls(eval(matrix, {"x": x, "R": lib.Rational}))
    b = cls(eval(rhs, {"x": x}))
    callback = None if predicate == "none" else (17 if predicate == "invalid" else zero)
    try:
        if method == "solve":
            result = a.LUsolve(b, iszerofunc=callback)
        else:
            result = getattr(a, method)(iszerofunc=callback, rankcheck=True)
        outcome = ("ok", describe(lib, result))
    except Exception as e:  # noqa: BLE001 - compare exact public errors
        outcome = ("error", type(e).__name__, e.args)
    return outcome


CASES = [
    ("[[0, 2], [3, 4]]", "[[1, 2], [3, 4]]"),
    ("[[R(1,2), 2], [3, R(4,5)]]", "[[1], [2]]"),
    ("[[x, 1], [1, 0]]", "[[1, 2], [3, 4]]"),
    ("[[(x+1)**2-x**2-2*x-1, x], [x, 0]]", "[[1], [1]]"),
    ("[[1, 2], [2, 4]]", "[[1], [2]]"),
    ("[[1, 0], [0, 1], [1, 1]]", "[[1, 2], [3, 4], [4, 6]]"),
    ("[[1, 0], [0, 1], [1, 1]]", "[[1], [3], [7]]"),
    ("[[1, 0, 1], [0, 1, 1]]", "[[1], [2]]"),
    ("[[1, 0], [0, 1]]", "[[1]]"),
    ("[[0]]", "[[1]]"),
    ("[]", "[]"),
]


@pytest.mark.parametrize("immutable", [False, True])
@pytest.mark.parametrize(
    "method", ["solve", "LUdecomposition", "LUdecomposition_Simple"]
)
@pytest.mark.parametrize(
    "predicate",
    [
        "default",
        "unknown",
        "expand",
        "bool",
        "raise",
        "zero",
        "list",
        "true",
        "symbol",
        "none",
        "invalid",
    ],
)
@pytest.mark.parametrize("matrix,rhs", CASES)
def test_lu_callback_comparison(matrix, rhs, method, predicate, immutable):
    args = matrix, rhs, method, predicate, immutable
    actual, expected = evaluate(sympy_bela, *args), evaluate(sympy, *args)
    if actual != expected and predicate in ("default", "unknown", "zero"):
        # Intentional difference: SymPy divides by an undecided zero, see
        # docs/known-differences/elimination-divides-by-zeros-in-another-form.md
        check_elimination(matrix, rhs, method, predicate)
        return
    assert actual == expected


def check_elimination(matrix, rhs, method, predicate):
    lib = sympy_bela
    x = lib.Symbol("x")
    a = lib.Matrix(eval(matrix, {"x": x, "R": lib.Rational}))
    b = lib.Matrix(eval(rhs, {"x": x}))
    zero = {"unknown": lambda e: None, "zero": lambda e: 0, "default": lambda e: e.is_zero}[predicate]
    if method == "solve":
        if a.rows == a.cols and a.rank() < a.rows:
            with pytest.raises(lib.matrices.exceptions.NonInvertibleMatrixError):
                a.LUsolve(b, iszerofunc=zero)
            return
        found = a.LUsolve(b, iszerofunc=zero)
        assert (a * found - b).applyfunc(lib.simplify).is_zero_matrix
        return
    if method == "LUdecomposition":
        lower, upper, swaps = a.LUdecomposition(iszerofunc=zero)
    else:
        both, swaps = a.LUdecomposition_Simple(iszerofunc=zero)
        lower = lib.Matrix(a.rows, a.rows, lambda i, j: both[i, j] if i > j else int(i == j))
        upper = lib.Matrix(a.rows, a.cols, lambda i, j: both[i, j] if i <= j else 0)
    difference = lower * upper - a.permute_rows(swaps)
    assert difference.applyfunc(lib.simplify).is_zero_matrix


@pytest.mark.parametrize(
    "method", ["LUsolve", "LUdecomposition", "LUdecomposition_Simple"]
)
def test_callback_exception_identity(method):
    marker = RuntimeError("native callback marker")

    def zero(e):
        assert isinstance(e, sympy_bela.Basic)
        raise marker

    a = sympy_bela.eye(2)
    args = (sympy_bela.ones(2, 1),) if method == "LUsolve" else ()
    with pytest.raises(RuntimeError) as caught:
        getattr(a, method)(*args, iszerofunc=zero)
    assert caught.value is marker


@pytest.mark.parametrize("assumption", ["nonzero", "zero", "positive", "real"])
@pytest.mark.parametrize("immutable_rhs", [False, True])
def test_assumptions_callable_object_and_rhs_class(assumption, immutable_rhs):
    def run(lib):
        x = lib.Symbol("x", **{assumption: True})

        class Predicate:
            def __call__(self, e):
                return e.is_zero

        a = lib.Matrix([[x, 1], [1, 0]])
        cls = lib.ImmutableMatrix if immutable_rhs else lib.Matrix
        b = cls([[1, 2], [3, 4]])
        result = a.LUsolve(b, iszerofunc=Predicate())
        return describe(lib, result)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("rankcheck", [False, True])
@pytest.mark.parametrize("shape", [(0, 3), (3, 0), (1, 3), (3, 1)])
def test_empty_rectangular_rank_options(rankcheck, shape):
    def run(lib):
        def zero(e):
            return e.is_zero

        a = lib.ImmutableMatrix.zeros(*shape)
        try:
            result = a.LUdecomposition_Simple(iszerofunc=zero, rankcheck=rankcheck)
            return describe(lib, result)
        except Exception as e:  # noqa: BLE001
            return (type(e).__name__, e.args)

    assert run(sympy_bela) == run(sympy)


def test_consistency_callback_valueerror_not_translated():
    def run(lib):
        def zero(e):
            if e == 0:
                raise ValueError("consistency marker")
            return e.is_zero

        try:
            lib.Matrix([[1], [1]]).LUsolve(lib.Matrix([2, 2]), iszerofunc=zero)
        except Exception as e:  # noqa: BLE001
            return type(e).__name__, e.args
        raise AssertionError("callback not reached")

    assert run(sympy_bela) == run(sympy)
