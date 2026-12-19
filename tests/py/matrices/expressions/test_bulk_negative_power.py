"""Bulk conversion shares matrix work, not element-evaluation semantics."""

from importlib import import_module

import pytest
import sympy_bela.sympy as sympy_bela

CASES = [
    ("ImmutableMatrix([[1, 2], [3, 5]])", -1),
    ("ImmutableMatrix([[1, 2], [3, 5]])", -2),
    ("ImmutableMatrix([[1, 2], [3, 5]])", -3),
    ("ImmutableMatrix([[2, 0, 1], [0, 3, 2], [1, 1, 1]])", -1),
    ("ImmutableMatrix([[2, 0, 1], [0, 3, 2], [1, 1, 1]])", -2),
    ("MatrixSymbol('A', 1, 1)", -1),
    ("MatrixSymbol('A', 2, 2)", -1),
    ("FunctionMatrix(2, 2, Lambda((i, j), (i + 1)**j))", -1),
    ("MatPow(MatrixSymbol('A', 2, 2), -1)", -2),
]


def build(engine, source, exponent):
    scope = vars(engine).copy()
    scope.update(zip(("i", "j"), engine.symbols("i j", integer=True)))
    return engine.MatPow(eval(source, scope), exponent)


@pytest.mark.parametrize("source,exponent", CASES)
def test_bulk_matches_legacy_entries_and_oracle(
    source, exponent, stored_sympy_reference
):
    def refresh():
        import sympy

        return str(build(sympy, source, exponent).as_explicit())

    expected = stored_sympy_reference(
        "str(sympy.MatPow(eval(source, sympy exports with integer i and j), "
        "exponent).as_explicit())",
        {"source": source, "exponent": exponent},
        refresh,
    )
    value = build(sympy_bela, source, exponent)
    rows, cols = map(int, value.shape)
    # These calls still use the original MatPow._entry path independently.
    legacy = sympy_bela.ImmutableMatrix(rows, cols, lambda i, j: value[i, j])
    bulk = value.as_explicit()
    assert bulk == legacy
    assert str(bulk) == expected
    assert bulk.shape == legacy.shape
    assert type(bulk) is sympy_bela.ImmutableDenseMatrix


def test_empty_and_symbolic_shapes_and_singular_matrices(stored_sympy_reference):
    def snapshot(engine):
        empty = engine.MatPow(engine.MatrixSymbol("E", 0, 0), -1).as_explicit()
        assert empty.shape == (0, 0)
        entries = list(empty)
        assert entries == []
        n = engine.Symbol("n", integer=True, positive=True)
        with pytest.raises(ValueError, match="symbolic shape") as symbolic:
            engine.MatPow(engine.MatrixSymbol("A", n, n), -1).as_explicit()
        with pytest.raises(
            engine.matrices.exceptions.NonInvertibleMatrixError
        ) as singular:
            engine.MatPow(engine.ImmutableMatrix([[1, 2], [2, 4]]), -1).as_explicit()
        return [
            list(map(int, empty.shape)),
            entries,
            type(symbolic.value).__name__,
            type(singular.value).__name__,
        ]

    def refresh():
        import sympy

        return snapshot(sympy)

    expected = stored_sympy_reference(
        "Capture shape and entries or exception class from sympy.MatPow(base, -1).as_explicit()",
        {
            "bases": [
                "MatrixSymbol('E', 0, 0)",
                "MatrixSymbol('A', n, n) with positive integer n",
                "ImmutableMatrix([[1, 2], [2, 4]])",
            ]
        },
        refresh,
    )
    assert snapshot(sympy_bela) == expected


def test_float_entries_preserve_the_existing_operation_path():
    matrix = sympy_bela.ImmutableMatrix([[sympy_bela.Float("1.0"), 2], [0, sympy_bela.Float("3.0")]])
    power = sympy_bela.MatPow(matrix, -2)
    legacy = sympy_bela.ImmutableMatrix(2, 2, lambda i, j: power[i, j])
    assert power.as_explicit() == legacy


def test_symbol_product_inverse_entries_match_sympy_before_and_after_cache_clear(
    stored_sympy_reference,
):
    def snapshot(engine):
        clear_cache = import_module(f"{engine.__name__}.core.cache").clear_cache
        a = engine.MatrixSymbol("A", 5, 2)
        inverse = (a.T * a).I
        values = []
        for clear in (True, False, True):
            if clear:
                clear_cache()
            # Evaluate a scalar entry first, then the bulk and remaining entries.
            outputs = (inverse[1, 0], inverse.as_explicit(), inverse[0, 1])
            values.append(
                [[type(x).__name__, str(x), engine.srepr(x)] for x in outputs]
            )
        return values

    def refresh():
        import sympy

        rounds = snapshot(sympy)
        assert rounds == [rounds[0]] * 3
        return rounds[0]

    expected = stored_sympy_reference(
        "Read type, str, and srepr of sympy inverse[1, 0], inverse.as_explicit(), "
        "and inverse[0, 1] in order, clearing core.cache before rounds 1 and 3; "
        "store one round after checking that all three match",
        {"inverse": "(MatrixSymbol('A', 5, 2).T * MatrixSymbol('A', 5, 2)).I"},
        refresh,
    )
    assert snapshot(sympy_bela) == [expected] * 3
