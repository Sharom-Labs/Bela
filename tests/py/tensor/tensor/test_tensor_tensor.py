"""Tensors with abstract indices (``sympy.tensor.tensor``) against SymPy:
construction, products and sums, canonicalization, metrics, printing and
``replace_with_arrays``."""

import copy
import importlib
import inspect
import pickle
import warnings

import pytest
from compat_imports import import_compat

SETUP = """
L = TensorIndexType('L', dim=4)
i, j, k = tensor_indices('i j k', L)
A, B = tensor_heads('A B', [L])
C = TensorHead('C', [L, L], TensorSymmetry.fully_symmetric(2))
R = TensorHead('R', [L]*4, TensorSymmetry.riemann())
x = Symbol('x')
g = L.metric
"""

CASES = [
    "L",
    "Tuple(L)",
    "-i",
    "C",
    "-A(i)",
    "2*A(i)*B(-i)",
    "(1 + x)*A(i)",
    "A(i) - 2*B(i)",
    "x*A(i) - B(i)",
    "A(i)/2",
    "(A(i) + B(i))*x",
    "C(i, j)*A(-j)",
    "canon_bp(C(j, i)*A(-i)*B(-j))",
    "canon_bp(C(i, j)*C(-j, -i))",
    "canon_bp(R(i, j, k, -k))",
    "riemann_cyclic(R(i, j, k, -k))",
    "(g(i, j)*A(-j)).contract_metric(g)",
    "(L.delta(i, -j)*A(j)).contract_delta(L.delta)",
    "C.symmetry",
    "L.epsilon",
    "C(i, j).free",
    "(C(i, j)*A(-j)).dum",
    "TensorElement(C(i, j), {i: 1})",
    "PartialDerivative(A(i), A(j))",
    "PartialDerivative(A(i)*B(j), A(k)).get_indices()",
    "PartialDerivative(A(i)*B(j), A(k)).get_free_indices()",
    "PartialDerivative._contract_indices_for_derivative(A(i)*B(j), [A(k)])[2:]",
    "PartialDerivative(A(i)*B(-i), A(k)).get_indices()",
    "PartialDerivative(A(i)*B(-i), A(k)).get_free_indices()",
    "PartialDerivative._contract_indices_for_derivative(A(i)*B(-i), [A(k)])[2:]",
    "(A(i)*B(-i)).replace_with_arrays({A(i): [1, 2, 3, 4], B(i): [x, 0, 0, 1], L: diag(1, -1, -1, -1)})",
    "C(i, j).substitute_indices((i, k))",
    "Add(A(i), B(i))",
    "(x*2).xreplace({x: A(i)})",
    "A(i).rewrite(Indexed)",
]


def run(mod, expr):
    ns = {}
    exec(  # noqa: S102
        f"from {mod} import *\nfrom {mod}.tensor.tensor import *\n"
        f"from {mod}.tensor.toperators import PartialDerivative\n"
        f"from {mod}.tensor.indexed import Indexed",
        ns,
    )
    exec(SETUP, ns)  # noqa: S102
    try:
        e = eval(expr, ns)
    except Exception as ex:  # noqa: BLE001
        return f"{type(ex).__name__}: {ex}"
    return f"{e} | {ns['srepr'](e)} | {type(e).__name__}"


@pytest.mark.parametrize("expr", CASES)
def test_matches_sympy(expr):
    assert run("sympy_bela.sympy", expr) == run("sympy", expr)


def tensor_module(root):
    return importlib.import_module(root + ".tensor.tensor")


@pytest.mark.parametrize(
    "path",
    [
        "TensExpr.fun_eval",
        "Tensor.commutes_with",
        "TensorIndexType.__lt__",
        "TensorIndex.__lt__",
        "TensorHead.__lt__",
    ],
)
def test_method_signature(path):
    def resolve(root):
        value = tensor_module(root)
        for part in path.split("."):
            value = getattr(value, part)
        return value

    assert inspect.signature(resolve("sympy_bela")) == inspect.signature(resolve("sympy"))


@pytest.mark.parametrize("kind", ["Tensor", "TensMul", "TensAdd"])
@pytest.mark.parametrize("replace", [False, True])
def test_fun_eval_values_and_warning(kind, replace):
    def run(root):
        module = tensor_module(root)
        space = module.TensorIndexType("L", dim=3)
        i, j, k = module.tensor_indices("i j k", space)
        a, b = module.TensorHead("A", [space]), module.TensorHead("B", [space])
        expr = {"Tensor": a(i), "TensMul": a(i) * b(j), "TensAdd": a(i) + b(i)}[kind]
        pairs = [(i, k)] if replace else []
        with warnings.catch_warnings(record=True) as caught:
            warnings.simplefilter("always")
            result = expr.fun_eval(*pairs)
        return str(result), [
            (type(item.message).__name__, str(item.message)) for item in caught
        ]

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_fun_eval_warning_location_is_the_call_site(root):
    module = tensor_module(root)
    space = module.TensorIndexType("L", dim=3)
    i = module.TensorIndex("i", space)
    expr = module.TensorHead("A", [space])(i)
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        line = inspect.currentframe().f_lineno + 1
        expr.fun_eval()
    assert len(caught) == 1
    assert caught[0].filename == __file__
    assert caught[0].lineno == line


@pytest.mark.parametrize("left", [0, 1, 2])
@pytest.mark.parametrize("right", [0, 1, 2])
def test_commutes_with_across_comm_groups(left, right):
    def run(root):
        module = tensor_module(root)
        space = module.TensorIndexType("L", dim=3)
        i = module.TensorIndex("i", space)
        a = module.TensorHead("A", [space], comm=left)(i)
        b = module.TensorHead("B", [space], comm=right)(i)
        return a.commutes_with(b)

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("root", ["sympy", "sympy_bela"])
def test_equal_named_types_are_incomparable_not_equal(root):
    tensor = tensor_module(root)
    L = tensor.TensorIndexType("L", dim=3)
    L4 = tensor.TensorIndexType("L", dim=4)
    M = tensor.TensorIndexType("M", dim=3)
    i, j = tensor.tensor_indices("i,j", L)
    i4 = tensor.TensorIndex("i", L4)
    A = tensor.TensorHead("A", [L])
    A4 = tensor.TensorHead("A", [L4])
    B = tensor.TensorHead("B", [L])
    for left, right in [(L, M), (i, j), (A, B)]:
        assert left < right
        assert not right < left
    for left, right in [(L, L4), (i, i4), (A, A4)]:
        assert left != right
        assert not left < right
        assert not right < left


def test_get_coeff_source_shapes():
    for library in ("sympy", "sympy_bela"):
        root = import_compat(library)
        tensors = tensor_module(library)
        index_type = tensors.TensorIndexType("coeff_L")
        index = tensors.TensorIndex("coeff_i", index_type)
        left = tensors.TensorHead("coeff_A", [index_type])(index)
        right = tensors.TensorHead("coeff_B", [index_type])(index)
        assert tensors.get_coeff(left) is root.S.One
        assert tensors.get_coeff(2 * left) == root.Integer(2)
        marker = object()
        assert tensors.get_coeff(marker) is marker
        with pytest.raises(
            ValueError, match="^no coefficient associated to this tensor expression$"
        ):
            tensors.get_coeff(left + right)


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_tensor_family_copy_and_pickle(package):
    t = tensor_module(package)
    L = t.TensorIndexType("SlimL", dim=2)
    i = t.TensorIndex("i", L)
    A = t.TensorHead("SlimA", [L])
    assert A(i).get_indices() == [i]
    assert (-i).tensor_index_type == L
    for obj in (L, i, A, A(i)):
        assert copy.copy(obj) == obj
        assert copy.deepcopy(obj) == obj
        for protocol in range(6):
            if protocol < 2:
                with pytest.raises(NotImplementedError, match="protocol 2 or higher"):
                    pickle.dumps(obj, protocol)
            else:
                assert pickle.loads(pickle.dumps(obj, protocol)) == obj


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_deprecated_array_data_keeps_identity_and_in_place_edits(package):
    t = tensor_module(package)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        L = t.TensorIndexType("SlimDataL", dim=2)
        L.data = [1, 1]
        A = t.TensorHead("SlimDataA", [L])
        try:
            A.data = [1, 2]
            stored = A.data
            assert A.data is stored
            stored[0] = 7
            assert A.data is stored
            assert list(A.data) == [7, 2]
            A.data = [3, 4]
            assert A.data is not stored
            assert list(A.data) == [3, 4]
            del A.data
            assert A.data is None
        finally:
            del A.data
            del L.data


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_manager_clear_and_commutation_validation(package):
    t = tensor_module(package)
    manager = t.TensorManager
    a, b = import_compat(package).symbols("SlimGroupA SlimGroupB")
    try:
        manager.set_comm(a, b, 1)
        i = manager.comm_symbols2i(a)
        j = manager.comm_symbols2i(b)
        assert manager.get_comm(i, j) == 1
        assert manager.get_comm(j, i) == 1
        with pytest.raises(
            ValueError, match="`c` can assume only the values 0, 1 or None"
        ):
            manager.set_comm(a, b, "1")
    finally:
        manager.clear()
