"""``ArrayPrinter``'s ``einsum``/``transpose``/``add``/``zeros`` forms of
array expressions in the NumPy, CuPy and TensorFlow printers, against
SymPy's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def sub(module, name):
    return importlib.import_module(f"{module.__name__}.{name}")


ARRAY_CASES = [
    "ZeroArray(5)",
    "OneArray(2, 3)",
    "ArrayContraction(A, [2, 3])",
    "ArrayContraction(A, [2], [3])",
    "ArrayDiagonal(A, [2, 3, 4])",
    "ArrayDiagonal(A, [0, 1], [2, 3])",
    "ArrayTensorProduct(M, N)",
    "ArrayContraction(ArrayTensorProduct(M, N), (1, 2))",
    "ArrayAdd(M, N, P)",
    "PermuteDims(M, [1, 0])",
    "PermuteDims(ArrayTensorProduct(M, N), [1, 2, 3, 0])",
    "ArrayDiagonal(ArrayTensorProduct(M, N), (1, 2))",
    "Assignment(I[i, j, k], I[i, j, k])",
]


@pytest.mark.parametrize(
    "printer", ["NumPyPrinter", "CuPyPrinter", "TensorflowPrinter"]
)
@pytest.mark.parametrize("source", ARRAY_CASES)
def test_array_printer(source, printer, sympy_reference):
    def run(module):
        ae = sub(module, "tensor.array.expressions")
        ns = {k: getattr(ae, k) for k in dir(ae) if not k.startswith("_")}
        ns["Assignment"] = sub(module, "codegen.ast").Assignment
        ns["A"] = ae.ArraySymbol("A", (4, 4, 6, 6, 6))
        for s in "MNP":
            ns[s] = module.MatrixSymbol(s, 2, 2)
        ns["I"] = module.IndexedBase("I")
        ns["i"], ns["j"], ns["k"] = (
            module.Idx("i", (0, 1)),
            module.Idx("j", (2, 3)),
            module.Idx("k", (4, 5)),
        )
        mod = sub(
            module,
            "printing.tensorflow"
            if printer == "TensorflowPrinter"
            else "printing.numpy",
        )
        p = getattr(mod, printer)()
        return p.doprint(eval(source, ns)), sorted(p.module_imports)

    expected = sympy_reference.expected_value(
        ("test_array_printer", printer, source), lambda: run(sympy)
    )
    assert list(run(sympy_bela)) == list(expected)
