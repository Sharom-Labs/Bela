"""Array expressions to indexed form through the SymPy-private
``_ConvertArrayToIndexed`` visitor, against SymPy."""

import importlib

from compat_imports import import_compat


def module(lib):
    return importlib.import_module(
        f"{lib}.tensor.array.expressions.from_array_to_indexed"
    )


def examples(lib):
    root = import_compat(lib)
    ae = importlib.import_module(f"{lib}.tensor.array.expressions")
    i, j = root.symbols("i j")
    a, b = ae.ArraySymbol("A", (2, 2)), ae.ArraySymbol("B", (2, 2))
    return [
        (a, [i, j]),
        (ae.ZeroArray(2, 2), [i, j]),
        (ae.OneArray(2, 2), [i, j]),
        (ae.ArrayTensorProduct(a, b), [i, j, i, j]),
        (ae.ArrayContraction(ae.ArrayTensorProduct(a, b), (1, 2)), [i, j]),
        (ae.ArrayDiagonal(a, (0, 1)), [i]),
        (ae.PermuteDims(a, [1, 0]), [i, j]),
        (ae.ArrayAdd(a, b), [i, j]),
        (ae.Reshape(a, (4,)), [i]),
        (ae.ArrayElementwiseApplyFunc(root.Lambda(i, 2 * i), a), [i, j]),
        (root.MatrixSymbol("M", 2, 2), [i, j]),
    ]


def test_all_visitor_branches_and_persistent_counter():
    def run(lib):
        visitor = module(lib)._ConvertArrayToIndexed()
        values = []
        for _ in range(2):
            for expr, indices in examples(lib):
                value = visitor.do_convert(expr, indices)
                values.append((str(value), visitor.count_dummies))
        return values

    assert run("sympy_bela") == run("sympy")
