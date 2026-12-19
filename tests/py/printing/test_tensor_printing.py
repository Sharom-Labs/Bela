"""``latex`` and ``pretty`` of ``sympy.tensor.tensor`` expressions (indices,
tensors, ``TensMul``, ``TensAdd``, ``TensorElement`` and
``PartialDerivative``) against SymPy's."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def sub(module, name):
    return importlib.import_module(f"{module.__name__}.{name}")


def tensor_ns(module):
    t = sub(module, "tensor.tensor")
    tp = sub(module, "tensor.toperators")
    L = t.TensorIndexType("L")
    i, j, k, l, m, n = t.tensor_indices("i j k l m n", L)
    i0 = t.tensor_indices("i_0", L)
    A, B = t.tensor_heads("A B", [L])
    H = t.TensorHead("H", [L, L])
    K = t.TensorHead("K", [L, L, L, L])
    x = module.Symbol("x")
    return {
        "i": i,
        "j": j,
        "k": k,
        "l": l,
        "m": m,
        "n": n,
        "i0": i0,
        "A": A,
        "B": B,
        "H": H,
        "K": K,
        "x": x,
        "TensorElement": t.TensorElement,
        "PartialDerivative": tp.PartialDerivative,
    }


TENSOR_CASES = [
    "i",
    "-i",
    "A(i0)",
    "-3*A(i)",
    "K(i, -j, k, -i0)",
    "(1 + x)*A(i)",
    "H(i, -i)",
    "H(i, -j)*A(j)*B(k)",
    "A(i) + 3*B(i)",
    "A(-i) - B(-i)",
    "TensorElement(K(i, j, -k, -l), {i: 3, -k: 2})",
    "TensorElement(K(i, -j, k, l), {i: 3, k: 2})",
    "PartialDerivative(A(i), A(i))",
    "PartialDerivative(K(i, j, -k, -l), A(m), A(-n))",
    "PartialDerivative(B(-i) + A(-i), A(-j), A(-n))",
    "PartialDerivative(3*A(-i), A(-j), A(-n))",
]


@pytest.mark.parametrize("source", TENSOR_CASES)
def test_tensor_latex_and_pretty(source, sympy_reference):
    def run(module):
        e = eval(source, tensor_ns(module))
        return (
            module.latex(e),
            module.pretty(e, use_unicode=False),
            module.pretty(e, use_unicode=True),
        )

    expected = sympy_reference.expected_value(
        ("test_tensor_latex_and_pretty", source), lambda: run(sympy)
    )
    assert list(run(sympy_bela)) == list(expected)
