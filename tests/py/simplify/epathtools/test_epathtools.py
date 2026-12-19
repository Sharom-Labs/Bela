"""EPath and epath (selecting and modifying the parts of an expression
named by a path), against SymPy."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "epath('/*/[1:]', expr)",
    "epath('/*/[-1]', expr)",
    "epath('/*/[::2]', expr)",
    "epath('/*/[5]', expr)",
    "epath('/*/Number|Symbol', expr)",
    "epath('/*/*', expr, lambda e: e**2)",
    "epath('/*/[0]', expr, lambda e: e + 1)",
    "epath('/*', expr, lambda e, k: e*k, (2,))",
    "epath('/*', 2*x + 3*y*z)",
    "epath('/Mul/*', sin(2*x + 1) + 3*y*z + t)",
    "epath('/*/*/Add', t + sin(2*x + 1) + cos(2*x + 2*y + E))",
    "epath('/*/*/Add', t + sin(x + 1) + cos(x + y + E), lambda e: 2*e)",
    "epath('/[0:2]/Symbol', (x, y, z))",
    "repr(EPath(EPath('/*')))",
    "EPath('')",
    "EPath('x')",
    "EPath('/')",
    "EPath('/[0')",
    "EPath('/x+')",
    "EPath('/|x')",
]


def run(M, c):
    ns = public(M)
    t, x, y, z = M.symbols("t x y z")
    ns.update(t=t, x=x, y=y, z=z)
    ns["expr"] = [((x, 1, t), 2), ((3, y, 4), z)]
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return repr(v) if isinstance(v, str) else str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)


def module(lib):
    return importlib.import_module(lib.__name__ + ".simplify.epathtools")


def outcome(f):
    try:
        return ("ok", f())
    except Exception as error:  # noqa: BLE001 - compare reference exception contracts
        return (type(error).__name__, str(error))


PATHS = [
    "/*",
    "/Symbol",
    "/is_Symbol?",
    "/Symbol|Integer?",
    "/[0]",
    "/[-2]",
    "/[١_٠]",
    "/[+１２]",
    "/[:: -1]",
    "/[::0]",
    "/[1:2:3:4]",
    "/[1:2:bad:4]",
    "/[1:2:3:bad]",
    "/[1:2:3:4:5]",
    "/[",
    "/[]",
    "/[²]",
    "/[_2]",
    "/[2_]",
    "/[1__2]",
    "/x[1]tail",
    "/|",
    "/?",
    "/é|Ⅹ|²",
    "/\U0001e5d0",
    "/a b",
    "/\x1cSymbol\x1f",
    "/",
    "",
    "a",
    2,
    False,
    None,
    ["/"],
    b"/*",
]


@pytest.mark.parametrize("path", PATHS)
def test_parser(path):
    def check(lib):
        p = module(lib).EPath(path)
        return repr(p), p._path, p._epath, hasattr(p, "__dict__")

    assert outcome(lambda: check(sympy_bela)) == outcome(lambda: check(sympy))


def test_reverse_slice_and_no_match():
    EPath = module(sympy_bela).EPath
    p = EPath("/[::-1]")
    assert p.select((1, 2, 3)) == [3, 2, 1]
    assert p.apply((1, 2, 3), lambda v: v + 1) == (2, 3, 4)
    expr = [[1], [2]]
    result = EPath("/missing").apply(expr, None)
    assert result == expr and result is not expr and result[0] is expr[0]
    assert EPath("/[99]").select(expr) == []
    assert EPath("/*/int").select((1, [2], [3, 4])) == [2, 3, 4]


@pytest.mark.parametrize(
    "operation",
    [
        copy.copy,
        copy.deepcopy,
        *[
            lambda p, protocol=n: pickle.loads(pickle.dumps(p, protocol))
            for n in range(pickle.HIGHEST_PROTOCOL + 1)
        ],
    ],
)
def test_copy_pickle_errors(operation):
    observations = [
        outcome(lambda lib=lib: operation(module(lib).EPath("/*")))
        for lib in (sympy, sympy_bela)
    ]
    assert observations[0] == observations[1]


def test_constructor_subclass_and_hooks():
    EPath = module(sympy_bela).EPath

    class P(EPath):
        def _has(self, expr, attrs, types):
            return expr != 2

    p = P("/*")
    assert repr(p) == "P('/*')"
    assert EPath(p) is p
    assert p.select([1, 2, 3]) == [1, 3]
    assert p.apply([1, 2, 3], lambda v: v + 10) == [11, 2, 13]
    assert p._hasattrs(1, []) is True
    assert p._hastypes(1, ["int", "object"]) is True
    assert p._hastypes(True, ["int"]) is True


@pytest.mark.parametrize(
    "args,kwargs",
    [
        (None, None),
        ((2,), {}),
        (False, []),
        (3, {}),
        ((), [1]),
        ((), {1: 2}),
        ((1,), {"n": 2}),
    ],
)
def test_callback_argument_errors(args, kwargs):
    def callback(value, n=0):
        return value + n

    values = [
        outcome(
            lambda lib=lib: module(lib).EPath("/*").apply([1], callback, args, kwargs)
        )
        for lib in (sympy, sympy_bela)
    ]
    assert values[0] == values[1]


def test_attribute_name_errors():
    for attrs in ([1], [None], ["missing", 1]):
        values = [
            outcome(
                lambda lib=lib, attrs=attrs: module(lib).EPath("/*")._hasattrs(1, attrs)
            )
            for lib in (sympy, sympy_bela)
        ]
        assert values[0] == values[1]


@pytest.mark.parametrize("factory", [None, int])
@pytest.mark.parametrize("values", [{}, {"ab": 1}])
def test_defaultdict_reconstruction_factory_error(factory, values):
    from collections import defaultdict

    original = defaultdict(factory, values)
    with pytest.raises(TypeError, match="^first argument must be callable or None$"):
        module(sympy_bela).EPath("/missing").apply(original, None)
