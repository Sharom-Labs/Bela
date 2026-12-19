"""The deprecated components data of tensors (``.data``, iteration,
indexing, ``**``, ``get_matrix``) against SymPy: values, array classes and
errors."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

SETUP = """
L = TensorIndexType('Lv', dim=2)
i, j, k = tensor_indices('i j k', L)
u = TensorHead('u', [L])
F = TensorHead('F', [L]*2)
S = TensorHead('S', [L]*2, TensorSymmetry.fully_symmetric(2))
N = TensorIndexType('Nv')
n0, n1 = tensor_indices('n0 n1', N)
V = TensorHead('V', [N])
x = Symbol('x')
L.data = [-1, 1]
u.data = [1, x]
F.data = [[1, 2], [3, 4]]
N.data = [[1, 1], [1, 0]]
V.data = [2, 3]
"""

CASES = [
    "L.data",
    "u.data",
    "u(i).data",
    "u(-i).data",
    "(u(i)*u(j)).data",
    "(u(i)*u(-i)).data",
    "(x*u(i)).data",
    "(u(i) + u(i)).data",
    "(F(i, j) + F(j, i)).data",
    "(F(i, j)*u(-j) - 2*u(i)).data",
    "(u(i)*u(-i) - 1).data",
    "L.metric(i, j).data",
    "L.metric(-i, j).data",
    "L.metric(-i, -j).data",
    "L.delta(i, -j).data",
    "F(i, -i).data",
    "F(-i, -j).data",
    "(F(i, j)*u(k)).data",
    "list(F)",
    "list(u(-i))",
    "list(3*F(i, j))",
    "F(-i, j)[1, 0]",
    "(x*u(i)*u(j))[1, 1]",
    "u**2",
    "u(i)**1",
    "F**2",
    "F(i, -j).get_matrix()",
    "u(-i).get_matrix()",
    "(V(n0)*V(-n0)).data",
    "V(-n0).data",
    "L.get_kronecker_delta()",
    "L.get_epsilon()",
    "list(F(i, j) + F(j, i))",
    "setattr(3*u(i), 'data', [1, 2])",
    "setattr(F(i, j) + F(j, i), 'data', [[1, 2], [3, 4]])",
    "delattr(u(i), 'data')",
    "setattr(u, 'data', [1, 2, 3])",
    "setattr(L, 'data', [[[1]]])",
    "setattr(L, 'data', [[1, 2]])",
    "setattr(S, 'data', [[1, 2], [3, 4]])",
    "(setattr(S, 'data', [[1, 2], [2, 4]]), S(-i, j).data)",
    "(setattr(F(-i, j), 'data', [[1, 0], [0, 1]]), F.data)",
    "(F._components_data_full_destroy(), F.data, F(i, j).data)",
    "(L._components_data_full_destroy(), L.data)",
    "(delattr(u, 'data'), u.data, (u(i)*u(j)).data)",
    "(F(i, j)*u(-j)).data",
    # a head's data is the stored array itself: edits in place are its data
    "u.data is u.data",
    "F.data is F.data",
    "(lambda d: (d.__setitem__(0, 5), u.data, u(-i).data, (u(i)*u(j)).data))(u.data)",
    "(lambda d: (d.__setitem__((0, 1), x), F.data, F(i, -i).data))(F.data)",
    (
        "(lambda a: (setattr(u, 'data', a), a.__setitem__(1, 7), u.data is a, u(i).data))"
        "(MutableDenseNDimArray([1, 2]))"
    ),
    "(lambda d: (setattr(u, 'data', [3, 4]), d, u.data, u.data is d))(u.data)",
    "(lambda d: (delattr(u, 'data'), d.__setitem__(0, 9), u.data))(u.data)",
]


def run(mod, expr):
    ns = {}
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        exec(  # noqa: S102
            f"from {mod} import *\nfrom {mod}.tensor.tensor import *",
            ns,
        )
        try:
            exec(SETUP, ns)  # noqa: S102
            e = eval(expr, ns)
        except Exception as ex:  # noqa: BLE001
            return ("err", type(ex).__name__, str(ex))
    return ("ok", str(e), type(e).__name__)


@pytest.mark.parametrize("expr", CASES)
def test_valued_matches_sympy(expr, sympy_reference):
    expected = sympy_reference.expected_value(
        ("test_valued_matches_sympy", SETUP, expr), lambda: run(sympy.__name__, expr)
    )
    assert run(sympy_bela.__name__, expr) == expected
