"""In-place dense matrix kernels (polys.matrices.dense, add_columns) against SymPy:
results, observable mutation, no element coercion, and errors."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy.polys.matrices import dense as oracle
from sympy_bela.sympy import QQ
from sympy_bela.sympy.polys.matrices import dense as actual


@pytest.mark.parametrize("name", ["ddm_iadd", "ddm_isub"])
@pytest.mark.parametrize(
    "a,b",
    [
        ([], []),
        ([[]], [[]]),
        ([[1, 2], [3, 4]], [[5, 6], [7, 8]]),
        ([[1, 2, 3], [4]], [[5]]),
        ([[1]], [[2], [3]]),
        ([[2**1024, -(2**512)]], [[2**1024, 2**513]]),
    ],
)
def test_values_shapes_row_identity_and_unmodified_source(name, a, b):
    expected = [r[:] for r in a]
    observed = [r[:] for r in a]
    rows = observed[:]
    source = [tuple(r) for r in b]
    assert getattr(oracle, name)(expected, source) is None
    assert getattr(actual, name)(observed, source) is None
    assert observed == expected
    assert all(x is y for x, y in zip(observed, rows))
    assert source == [tuple(r) for r in b]


@pytest.mark.parametrize("name", ["ddm_iadd", "ddm_isub"])
def test_aliasing_and_generator_sources(name):
    for module in (oracle, actual):
        row = [3]
        matrix = [row, row]
        getattr(module, name)(matrix, matrix)
        # Repeated references are observed live, not snapshotted as values.
        assert row == ([12] if name == "ddm_iadd" else [0])
        assert matrix[0] is matrix[1] is row
    expected, observed = [[1, 2]], [[1, 2]]
    getattr(oracle, name)(expected, (iter([3, 4]) for _ in range(1)))
    getattr(actual, name)(observed, (iter([3, 4]) for _ in range(1)))
    assert observed == expected


@pytest.mark.parametrize("name", ["ddm_iadd", "ddm_isub"])
def test_errors_preserve_prior_mutations(name):
    for module in (oracle, actual):
        a = [[1]]
        with pytest.raises(IndexError):
            getattr(module, name)(a, [[2, 3]])
        assert a == ([[3]] if name == "ddm_iadd" else [[-1]])

        def broken_rows():
            raise ValueError("row iteration failed")
            yield  # Make this a generator.

        with pytest.raises(ValueError, match="row iteration failed"):
            getattr(module, name)(broken_rows(), [[1]])


def scale(module, name, matrix, scalar=3):
    function = getattr(module, name)
    return function(matrix) if name == "ddm_ineg" else function(matrix, scalar)


@pytest.mark.parametrize("name", ["ddm_ineg", "ddm_imul", "ddm_irmul"])
@pytest.mark.parametrize(
    "source,scalar",
    [
        ([], 3),
        ([[]], 0),
        ([[1, -2], [], [3]], 7),
        ([[2**1024, -(2**512)]], 2**256),
        ([[1, 2]], 0),
    ],
)
def test_scaling_preserves_rows_and_arbitrary_precision(name, source, scalar):
    expected = [row[:] for row in source]
    observed = [row[:] for row in source]
    rows = observed[:]
    assert scale(oracle, name, expected, scalar) is None
    assert scale(actual, name, observed, scalar) is None
    assert observed == expected
    assert all(a is b for a, b in zip(rows, observed))


@pytest.mark.parametrize("name", ["ddm_ineg", "ddm_imul", "ddm_irmul"])
def test_scaling_errors_keep_prior_updates(name):
    class Broken:
        def __neg__(self):
            raise ValueError("element operation failed")

        def __mul__(self, other):
            raise ValueError("element operation failed")

        __rmul__ = __mul__

    for module in (oracle, actual):
        broken = Broken()
        row = [5, broken]
        with pytest.raises(ValueError, match="element operation failed"):
            scale(module, name, [row], 3)
        assert row[0] == (-5 if name == "ddm_ineg" else 15)
        assert row[1] is broken


def test_scaling_keeps_noncommutative_multiplication_order():
    import sympy_bela.sympy as sympy_bela

    a, b = sympy_bela.symbols("a b", commutative=False)
    right, left = [[a]], [[a]]
    actual.ddm_imul(right, b)
    actual.ddm_irmul(left, b)
    assert right == [[a * b]]
    assert left == [[b * a]]
    assert right != left


@pytest.mark.parametrize(
    "a,b,c",
    [
        ([], [], []),
        ([[]], [[]], []),
        ([[1]], [[2]], [[3]]),
        ([[1, 2], [3, 4]], [[5, 6], [7, 8]], [[9, 10], [11, 12]]),
        ([[1]], [[2, 3]], [[4], [5]]),
        ([[0, 0]], [[1, 2]], [[3, 4, 99], [5, 6]]),
        ([[2**1024]], [[-(2**512), 2**1024]], [[3], [2**512]]),
        ([[0]], [[1, 2]], [[3, 4], [5, 6]]),  # error after first cell
        ([[0], (0,)], [[1], [2]], [[3]]),  # write error after first row
        ([[0]], [["bad"]], [[1]]),  # sum's arithmetic error
    ],
)
def test_imatmul_values_shapes_errors_and_row_identity(a, b, c):
    from copy import deepcopy

    def run(module):
        target, left, right = deepcopy((a, b, c))
        rows = target[:]
        try:
            result = module.ddm_imatmul(target, left, right)
        except Exception as error:  # noqa: BLE001 - compare the error
            result = type(error).__name__
        assert all(x is y for x, y in zip(target, rows))
        return result, target, left, right

    assert run(actual) == run(oracle)


@pytest.mark.parametrize("kind", ["all", "left", "right", "repeated_row"])
def test_imatmul_live_aliases(kind):
    def run(module):
        a = [[1, 2], [3, 4]]
        b = [[5, 6], [7, 8]]
        c = [[9, 10], [11, 12]]
        if kind == "all":
            b = c = a
        elif kind == "left":
            b = a
        elif kind == "right":
            c = a
        else:
            a[1] = a[0]
        module.ddm_imatmul(a, b, c)
        return a, b, c

    assert run(actual) == run(oracle)


def test_imatmul_generators_and_single_use_rows():
    def run(module):
        a = [[1, 2], [3, 4]]
        b = (iter(row) for row in [[5, 6], [7, 8]])
        c = (iter(row) for row in [[9, 10], [11, 12]])
        module.ddm_imatmul(iter(a), b, c)
        return a

    assert run(actual) == run(oracle)


@pytest.mark.parametrize(
    "start,left",
    [
        (1e16, [1.0, -1e16]),
        (complex(1e16, 1e16), [complex(1, 1), complex(-1e16, -1e16)]),
        (-0.0, [-0.0]),
        (float("inf"), [float("-inf")]),
    ],
)
def test_imatmul_uses_builtin_sum_rounding(start, left):
    import struct

    def run(module):
        a = [[start]]
        module.ddm_imatmul(a, [left], [[1] for _ in left])
        value = a[0][0]
        if isinstance(value, complex):
            return struct.pack("!dd", value.real, value.imag)
        return struct.pack("!d", value)

    assert run(actual) == run(oracle)


def test_imatmul_preserves_arbitrary_coefficient_types():
    from decimal import Decimal
    from fractions import Fraction

    for cls in [Fraction, Decimal]:
        observed, expected = [[cls(1)]], [[cls(1)]]
        b, c = [[cls(2), cls(3)]], [[cls(4)], [cls(5)]]
        actual.ddm_imatmul(observed, b, c)
        oracle.ddm_imatmul(expected, b, c)
        assert observed == expected
        assert type(observed[0][0]) is cls


def test_non_list_error_uses_qualified_source_type_name():
    class Scope:
        class Rows(tuple):
            pass

    rows = Scope.Rows([[QQ(1)]])
    with pytest.raises(TypeError) as caught:
        actual.ddm_irref(rows)
    assert str(caught.value) == (
        "'test_non_list_error_uses_qualified_source_type_name.<locals>.Scope.Rows' "
        "object is not an instance of 'list'"
    )


def public(lib, name):
    module = "normalforms" if name == "add_columns" else "dense"
    return getattr(
        importlib.import_module(f"{lib.__name__}.polys.matrices.{module}"), name
    )


def data(lib, rows, domain, owned):
    k = getattr(lib, domain)
    rows = [[k(x) for x in row] for row in rows]
    if owned:
        cls = importlib.import_module(f"{lib.__name__}.polys.matrices.ddm").DDM
        return cls(rows, (len(rows), len(rows[0]) if rows else 0), k)
    return rows


def snapshot(rows):
    return [[str(x) for x in row] for row in rows]


@pytest.mark.parametrize("name", ["ddm_berk", "ddm_idet", "ddm_irref_den"])
@pytest.mark.parametrize(
    "rows", [[], [[0]], [[5]], [[1, 2], [3, 4]], [[0, 1], [2, 3]], [[2, 4], [1, 2]]]
)
@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize("owned", [False, True])
def test_result_and_mutation(name, rows, domain, owned):
    expected = data(sympy, rows, domain, owned)
    actual = data(sympy_bela, rows, domain, owned)
    result = public(sympy, name)(expected, getattr(sympy, domain))
    got = public(sympy_bela, name)(actual, getattr(sympy_bela, domain))
    assert str(got) == str(result)
    assert snapshot(actual) == snapshot(expected)
    assert all(getattr(sympy_bela, domain).of_type(x) for row in actual for x in row)


@pytest.mark.parametrize(
    "rows",
    [
        [[1]],
        [[1, 2], [3, 4]],
        [[0, 1], [2, 3]],
        [[1, 2, 3], [2, 4, 6]],
        [[1, 2], [3, 4], [5, 6]],
    ],
)
@pytest.mark.parametrize("owned", [False, True])
def test_lu_split_mutates_both_inputs(rows, owned):
    expected = data(sympy, rows, "QQ", owned)
    actual = data(sympy_bela, rows, "QQ", owned)
    zeros = [[0] * len(rows) for _ in rows]
    lower_expected = data(sympy, zeros, "QQ", owned)
    lower_actual = data(sympy_bela, zeros, "QQ", owned)
    result = public(sympy, "ddm_ilu_split")(lower_expected, expected, sympy.QQ)
    got = public(sympy_bela, "ddm_ilu_split")(lower_actual, actual, sympy_bela.QQ)
    assert got == result
    assert snapshot(actual) == snapshot(expected)
    assert snapshot(lower_actual) == snapshot(lower_expected)


@pytest.mark.parametrize("rows", [[], [[2]], [[1, 2], [3, 4]], [[0, 1], [2, 3]]])
@pytest.mark.parametrize("owned", [False, True])
def test_inverse_mutates_output_only(rows, owned):
    expected = data(sympy, rows, "QQ", owned)
    actual = data(sympy_bela, rows, "QQ", owned)
    zeros = [[0] * len(rows) for _ in rows]
    out_expected = data(sympy, zeros, "QQ", owned)
    out_actual = data(sympy_bela, zeros, "QQ", owned)
    before = snapshot(actual)
    result = public(sympy, "ddm_iinv")(out_expected, expected, sympy.QQ)
    got = public(sympy_bela, "ddm_iinv")(out_actual, actual, sympy_bela.QQ)
    assert got is result is None
    assert snapshot(actual) == before
    assert snapshot(out_actual) == snapshot(out_expected)


@pytest.mark.parametrize("i,j", [(0, 1), (1, 0), (0, 0), (-1, 0)])
@pytest.mark.parametrize("owned", [False, True])
def test_column_updates_and_aliases(i, j, owned):
    expected = data(sympy, [[1, 2], [3, 4]], "ZZ", owned)
    actual = data(sympy_bela, [[1, 2], [3, 4]], "ZZ", owned)
    public(sympy, "add_columns")(expected, i, j, 2, 3, 4, 5)
    assert public(sympy_bela, "add_columns")(actual, i, j, 2, 3, 4, 5) is None
    assert snapshot(actual) == snapshot(expected)


def test_columns_with_aliased_rows():
    row = [1, 2]
    actual = [row, row]
    expected_row = [1, 2]
    expected = [expected_row, expected_row]
    public(sympy, "add_columns")(expected, 0, 1, 2, 3, 4, 5)
    public(sympy_bela, "add_columns")(actual, 0, 1, 2, 3, 4, 5)
    assert actual == expected


@pytest.mark.parametrize("name", ["ddm_iinv", "ddm_idet", "ddm_berk"])
def test_nonsquare_errors_match_reference(name):
    def run(lib):
        rows = data(lib, [[1, 2, 3], [4, 5, 6]], "QQ", False)
        args = ([], rows, lib.QQ) if name == "ddm_iinv" else (rows, lib.QQ)
        errors = importlib.import_module(f"{lib.__name__}.polys.matrices.exceptions")
        error = {
            "ddm_iinv": errors.DMNonSquareMatrixError,
            "ddm_idet": IndexError,
            "ddm_berk": errors.DMShapeError,
        }[name]
        with pytest.raises(error) as caught:
            public(lib, name)(*args)
        return type(caught.value).__name__, str(caught.value)

    assert run(sympy_bela) == run(sympy)
