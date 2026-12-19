"""Exact forms and callback paths for symbolic-domain elimination."""

import importlib
import random

import pytest
import sympy_bela.sympy as sympy_bela


def matrix_inputs(rows=4, cols=4, seed=4, rational=False, kind="Matrix"):
    rng = random.Random(seed)
    coefficients = [
        [
            *(rng.randint(-2, 2) for _ in range(3)),
            rng.randint(1, 3) if rational else None,
        ]
        for _ in range(rows * cols)
    ]
    return {"rows": rows, "cols": cols, "kind": kind, "coefficients": coefficients}


def matrix(lib, inputs):
    x, y = lib.symbols("x y")
    data = []
    for a, b, c, shift in inputs["coefficients"]:
        value = a * x + b * y + c
        data.append(value if shift is None else value / (x + shift))
    return getattr(lib, inputs["kind"])(inputs["rows"], inputs["cols"], data)


def compare(stored, expression, inputs, run):
    def refresh():
        import sympy

        return run(sympy)

    key = {"matrix": inputs, "entry": "a*x + b*y + c; divide by x+shift if present"}
    assert run(sympy_bela) == stored(expression, key, refresh)


@pytest.mark.parametrize("rational", [False, True])
@pytest.mark.parametrize("seed", [1, 4])
def test_symbolic_det_exact_form(seed, rational, stored_sympy_reference):
    inputs = matrix_inputs(seed=seed, rational=rational)
    compare(
        stored_sympy_reference,
        "sympy.srepr(m.det())",
        inputs,
        lambda lib: lib.srepr(matrix(lib, inputs).det()),
    )


@pytest.mark.parametrize("seed", [1, 4])
def test_symbolic_rank(seed, stored_sympy_reference):
    inputs = matrix_inputs(rows=3, cols=4, seed=seed)

    def run(lib):
        m = matrix(lib, inputs)
        full = m.rank()
        m[2, :] = m[0, :]
        return [full, m.rank()]

    compare(
        stored_sympy_reference, "m.rank(); m[2, :] = m[0, :]; m.rank()", inputs, run
    )


def test_determinant_keeps_scc_factorization(stored_sympy_reference):
    inputs = matrix_inputs()

    def run(lib):
        x = lib.Symbol("x")
        m = lib.diag(matrix(lib, inputs), x + 1, x + 2)
        return lib.srepr(m.det())

    compare(
        stored_sympy_reference,
        "sympy.srepr(sympy.diag(m, x + 1, x + 2).det())",
        inputs,
        run,
    )


def test_rank_respects_assumed_zero_symbols(stored_sympy_reference):
    def run(lib):
        x = lib.Symbol("x", zero=True)
        y = lib.Symbol("y")
        # The domain would regard x as an independent indeterminate.
        return lib.Matrix([[y, y + x, 0], [y, y, 0], [0, 0, 1]]).rank()

    def refresh():
        import sympy

        return run(sympy)

    expected = stored_sympy_reference(
        "sympy.Matrix([[y, y + x, 0], [y, y, 0], [0, 0, 1]]).rank()",
        {"symbols": {"x": {"zero": True}, "y": {}}},
        refresh,
    )
    assert run(sympy_bela) == expected


@pytest.mark.parametrize("method", ["det", "rank", "rref", "nullspace"])
def test_custom_zero_test_is_not_bypassed(method, stored_sympy_reference):
    inputs = matrix_inputs(seed=1)

    def run(lib):
        calls = []

        def zero(value):
            calls.append(lib.srepr(value))
            return value.is_zero

        result = getattr(matrix(lib, inputs), method)(iszerofunc=zero)
        return [lib.srepr(result) if method == "det" else str(result), calls]

    def refresh():
        import sympy

        return run(sympy)

    # The stored answer keeps SymPy's callback trace; only the result and
    # whether the custom zero test was consulted at all are compared (the
    # order and arguments of the calls are not a contract).
    key = {"matrix": inputs, "entry": "a*x + b*y + c; divide by x+shift if present"}
    expected_result, expected_calls = stored_sympy_reference(
        f"m.{method}(iszerofunc=record_srepr_then_is_zero), with callback trace",
        key,
        refresh,
    )
    actual_result, actual_calls = run(sympy_bela)
    assert actual_result == expected_result
    assert bool(actual_calls) == bool(expected_calls)


@pytest.mark.parametrize("rational", [False, True])
@pytest.mark.parametrize(
    "kind",
    [
        "Matrix",
        pytest.param("ImmutableMatrix", marks=pytest.mark.slow),
        pytest.param("SparseMatrix", marks=pytest.mark.slow),
        pytest.param("ImmutableSparseMatrix", marks=pytest.mark.slow),
    ],
)
def test_rref_and_nullspace_forms(kind, rational, stored_sympy_reference):
    inputs = matrix_inputs(rows=3, cols=4, seed=3, kind=kind, rational=rational)

    def run(lib):
        m = matrix(lib, inputs)
        r, pivots = m.rref()
        # Keep the pivot container type as well as its indices in JSON.
        return [
            type(r).__name__,
            lib.srepr(r),
            [type(pivots).__name__, list(pivots)],
            [lib.srepr(v) for v in m.nullspace()],
        ]

    compare(
        stored_sympy_reference,
        "type and srepr of m.rref(); pivots; srepr of m.nullspace()",
        inputs,
        run,
    )


def test_intermediate_simplification_disabled(stored_sympy_reference):
    inputs = matrix_inputs(seed=2)

    def run(lib):
        utilities = importlib.import_module(lib.__name__ + ".matrices.utilities")
        m = matrix(lib, inputs)
        with utilities.dotprodsimp(False):
            r, pivots = m.rref()
            return [
                lib.srepr(r),
                [type(pivots).__name__, list(pivots)],
                [lib.srepr(v) for v in m.nullspace()],
            ]

    compare(
        stored_sympy_reference,
        "with dotprodsimp(False): srepr of m.rref(), pivots, and srepr of m.nullspace()",
        inputs,
        run,
    )
