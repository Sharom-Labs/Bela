"""ArrayComprehension and ArrayComprehensionMap beyond SymPy's own tests:
printing, the errors of bad limits, and a map rebuilt by subs or xreplace
through its `func` (keeping its lambda)."""

import functools
import importlib
import inspect
import types

import pytest
import sympy
import sympy.tensor.array
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.tensor.array as _bela_sympy_tensor_array  # noqa: F401 - load the submodule
from compat_imports import import_compat
from sympy import Lambda as ReferenceLambda
from sympy import Symbol as ReferenceSymbol
from sympy.tensor.array.array_comprehension import isLambda as reference_islambda
from sympy_bela.sympy import Lambda, Symbol
from sympy_bela.sympy.tensor.array.array_comprehension import isLambda

CASES = [
    "AC(i*j, (i, 1, 3), (j, 2, 4))",
    "srepr(AC(i, (i, 1, j + 1)))",
    "AC(i, (i, 1, j + 1)).subs(j, 2).doit()",
    "ACM(lambda x: x**2, (i, 1, k)).xreplace({k: 3}).doit()",
    "ACM(lambda x: x**2, (i, 1, k)).subs(k, 3).doit().tolist()",
    "ACM(lambda: 1, (i, 1, 3)).function",
    "AC(i, (i, 1, j + 1)).shape",
    "AC(i*j, (i, 1, 3)).free_symbols",
    "AC(i, (i, 1, 2.5))",
    "AC(i, (i, 3, 1))",
    "AC(i, (i, 1))",
    "ACM(i, (i, 1, 2))",
    "AC(i + j, (i, 1, 2), (j, 1, 2)).tomatrix()",
    "AC(i, (i, j, j + 2)).doit()",
    "len(AC(i, (i, j, j + 2)))",
    "AC(i, (i, 1, [1, 2]))",
]


def run(M, src):
    i, j, k = M.symbols("i j k")
    ns = {
        "AC": M.tensor.array.ArrayComprehension,
        "ACM": M.tensor.array.ArrayComprehensionMap,
        "srepr": M.srepr,
        "i": i,
        "j": j,
        "k": k,
    }
    try:
        return str(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_array_comprehension(src):
    assert run(sympy_bela, src) == run(sympy, src)


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_map_doit_and_reconstruction(package):
    s = import_compat(package)
    a = importlib.import_module(package + ".tensor.array.array_comprehension")
    i, j = s.symbols("i j")
    f = lambda x: x + 1
    obj = a.ArrayComprehensionMap(f, (i, 1, 2), (j, 3, 4))
    assert obj.doit().tolist() == [[4, 5], [7, 9]]
    assert obj.func(*obj.args).doit().tolist() == [[4, 5], [7, 9]]


@pytest.mark.parametrize("package", ["sympy", "sympy_bela"])
def test_map_callback_exceptions_are_not_replaced(package):
    s = import_compat(package)
    a = importlib.import_module(package + ".tensor.array.array_comprehension")
    i = s.Symbol("i")
    failure = RuntimeError("map callback")

    def raise_failure():
        raise failure

    obj = a.ArrayComprehensionMap(lambda: raise_failure(), (i, 1, 2))
    with pytest.raises(RuntimeError) as caught:
        obj.doit()
    assert caught.value is failure
    with pytest.raises(ValueError, match="Data type not supported"):
        a.ArrayComprehensionMap(raise_failure, (i, 1, 2))


def _named(value=None):
    return value


class _LambdaNamedCallable:
    __name__ = "<lambda>"

    def __call__(self):
        return None


def test_islambda_signature_and_name():
    assert inspect.signature(isLambda) == inspect.signature(reference_islambda)
    assert isLambda.__name__ == reference_islambda.__name__


@pytest.mark.parametrize(
    "value",
    [
        None,
        False,
        0,
        1,
        1.5,
        "<lambda>",
        [],
        {},
        (),
        len,
        _named,
        _LambdaNamedCallable(),
        functools.partial(_named),
        Symbol("x"),
        Lambda(Symbol("x"), Symbol("x")),
        ReferenceLambda(ReferenceSymbol("x"), ReferenceSymbol("x")),
        lambda: None,
        lambda value: value,
    ],
)
def test_islambda_matches_live_reference_islambda(value):
    assert isLambda(value) is reference_islambda(value)


@pytest.mark.parametrize("initial_lambda", [False, True])
def test_islambda_reads_live_function_name(initial_lambda):
    function = (
        (lambda: None)
        if initial_lambda
        else types.FunctionType(_named.__code__, _named.__globals__, "named")
    )
    for name in ("<lambda>", "renamed", "<lambda>"):
        function.__name__ = name
        assert isLambda(function) is reference_islambda(function)
        assert isLambda(function) is (name == "<lambda>")


def _comprehension_class(lib):
    return importlib.import_module(
        lib + ".tensor.array.array_comprehension"
    ).ArrayComprehension


def _make(lib, *limits):
    module = import_compat(lib)
    cls = _comprehension_class(lib)
    return cls(module.Symbol("i"), *(limits or [(module.Symbol("i"), 1, 2)]))


@pytest.mark.parametrize("protocol", range(6))
def test_copy_and_pickle_follow_live_basic_reconstruction(protocol):
    import copy

    def run(lib):
        obj = _make(lib)
        obj.extra = ["caller"]
        results = []
        for restored in (
            copy.copy(obj),
            copy.deepcopy(obj),
            _pickle_result(obj, protocol),
        ):
            if isinstance(restored, tuple):
                results.append(restored)
                continue
            results.append(
                (
                    str(restored),
                    tuple(map(str, restored.shape)),
                    str(restored.rank()),
                    hasattr(restored, "extra"),
                )
            )
        return results

    assert run("sympy_bela") == run("sympy")


def _pickle_result(obj, protocol):
    import pickle

    try:
        return pickle.loads(pickle.dumps(obj, protocol))
    except Exception as error:  # noqa: BLE001 - compare source protocol refusal
        return type(error).__name__, str(error)


def test_element_hook_during_expansion():
    def run(lib):
        module = import_compat(lib)

        class Child(_comprehension_class(lib)):
            def _get_element(self, values):
                return 2 * values[0]

        i = module.Symbol("i")
        obj = Child(i, (i, 1, 3))
        return str(obj._expand_array())

    assert run("sympy_bela") == run("sympy")


@pytest.mark.parametrize("kind", ["none", "list", "matrix"])
def test_nonbasic_function_arguments_follow_source_sympify(kind):
    def run(lib):
        module = import_compat(lib)
        cls = _comprehension_class(lib)
        function = {
            "none": None,
            "list": [1, None, [2]],
            "matrix": module.Matrix([[1, 2]]),
        }[kind]
        i = module.Symbol("i")
        obj = cls(function, (i, 1, 2))
        return type(obj.function).__name__, str(obj.function), obj.function is function

    assert run("sympy_bela") == run("sympy")


def test_constructor_accepts_a_replacement_limits_tuple():
    def run(lib):
        cls = _comprehension_class(lib)

        class Child(cls):
            @classmethod
            def _check_limits_validity(cls, function, limits):
                return ()

        i = import_compat(lib).Symbol("i")
        obj = Child(i)
        assert type(obj) is Child
        return tuple(map(str, obj.args)), obj.shape, obj.rank()

    assert run("sympy_bela") == run("sympy")
