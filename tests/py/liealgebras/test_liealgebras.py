"""``sympy_bela.liealgebras`` against ``sympy.liealgebras``: every method of the
Cartan types, ``RootSystem`` and ``WeylGroup``, for every series and the
ranks 0..9 (the invalid ones compare their errors), with the same values,
Python types, errors and printing."""

import copy
import gc
import importlib
import inspect
import pickle
import random
import weakref

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from tests.py.support.verified_sympy_bugs import (
    corrected_g2_element_order,
    corrected_weyl_matrix,
)

LETTERS = "ABCDEFG"
RANKS = range(10)
TYPES = [(letter, n) for letter in LETTERS for n in RANKS]


def lib(name):
    """The liealgebras modules and printers of SymPy or bela."""
    mods = {
        m: importlib.import_module(f"{name}.liealgebras.{m}")
        for m in (
            "cartan_type",
            "cartan_matrix",
            "dynkin_diagram",
            "root_system",
            "weyl_group",
        )
    }
    mods["top"] = sympy if name == "sympy" else sympy_bela
    return mods


SYMPY, BELA = lib("sympy"), lib("sympy_bela")
SERIES_RANKS = [
    ("A", 3),
    ("B", 3),
    ("C", 3),
    ("D", 4),
    ("E", 6),
    ("E", 7),
    ("E", 8),
    ("F", 4),
    ("G", 2),
]


def series(L, letter):
    """The ``Type<letter>`` class of SymPy's or bela's liealgebras."""
    name = L["top"].__name__
    module = importlib.import_module(f"{name}.liealgebras.type_{letter.lower()}")
    return getattr(module, f"Type{letter}")


def norm(x):
    """``x`` with the Python and SymPy types of everything inside it."""
    if isinstance(x, dict):
        return ("dict", [(k, norm(v)) for k, v in x.items()])
    if isinstance(x, (list, tuple)):
        return (type(x).__name__, [norm(v) for v in x])
    if isinstance(x, mpmath.mpf):
        return ("mpf", repr(x))
    if hasattr(x, "shape") and hasattr(x, "tolist"):
        return (type(x).__name__, x.shape, [norm(v) for v in x])
    if isinstance(x, (str, bool, int, float, type(None))):
        return (type(x).__name__, x)
    return (type(x).__name__, str(x))


def outcome(f, *args):
    try:
        return ("ok", norm(f(*args)))
    except Exception as e:  # noqa: BLE001
        return ("error", type(e).__name__, str(e))


def both(fn, *args):
    """``fn(lib, *args)`` on SymPy and on bela."""
    return outcome(fn, SYMPY, *args), outcome(fn, BELA, *args)


def printed(L, obj):
    """``str``, ``srepr`` and ``args`` of ``obj``."""
    return str(obj), L["top"].srepr(obj), obj.args


def method(obj, name, *args):
    """``obj.name(*args)``, with the AttributeError a missing method gives."""
    return getattr(obj, name)(*args)


CARTAN_METHODS = [
    ("rank",),
    ("dimension",),
    ("positive_roots",),
    ("highest_root",),
    ("roots",),
    ("cartan_matrix",),
    ("basis",),
    ("lie_algebra",),
    ("dynkin_diagram",),
]


def cartan_calls(n):
    calls = list(CARTAN_METHODS)
    calls += [("simple_root", i) for i in range(-2, n + 3)]
    calls += [
        ("basic_root", i, j)
        for i, j in [(0, 1), (1, 0), (0, n), (n, 0), (-1, 2), (2, 2), (0, 8)]
    ]
    return calls


@pytest.mark.parametrize("letter,n", TYPES, ids=[f"{t}{n}" for t, n in TYPES])
def test_cartan_type(letter, n):
    def make(L):
        return L["cartan_type"].CartanType(f"{letter}{n}")

    sp, sr = both(lambda L: printed(L, make(L)))
    assert sr == sp
    ours, theirs = outcome(make, BELA), outcome(make, SYMPY)
    assert ours == theirs
    if ours[0] != "ok" or ours[1] == ("NoneType", None):
        return
    for name, *args in cartan_calls(n):
        sp, sr = both(lambda L, a: method(make(L), *a), (name, *args))
        assert sr == sp, (name, args)
    for kind in ("cartan_matrix", "dynkin_diagram"):
        fn = "CartanMatrix" if kind == "cartan_matrix" else "DynkinDiagram"
        sp, sr = both(lambda L, k, f: getattr(L[k], f)(f"{letter}{n}"), kind, fn)
        assert sr == sp
        sp, sr = both(lambda L, k, f: getattr(L[k], f)([letter, n]), kind, fn)
        assert sr == sp


@pytest.mark.parametrize("letter,n", TYPES, ids=[f"{t}{n}" for t, n in TYPES])
def test_root_system(letter, n):
    def make(L):
        return L["root_system"].RootSystem(f"{letter}{n}")

    sp, sr = both(lambda L: str(make(L)))
    assert sr == sp
    if sp[0] != "ok":
        return
    calls = [
        ("simple_roots",),
        ("all_roots",),
        ("root_space",),
        ("cartan_matrix",),
        ("dynkin_diagram",),
    ]
    calls += [
        ("add_simple_roots", i, j) for i in range(-1, n + 2) for j in (1, n, n + 1)
    ]
    roots = outcome(lambda: make(SYMPY).all_roots())
    if roots[0] == "ok":
        rng = random.Random(f"{letter}{n}")
        values = list(make(SYMPY).all_roots().values())
        pairs = [(rng.choice(values), rng.choice(values)) for _ in range(30)]
        calls += [("add_as_roots", a, b) for a, b in pairs]
    for name, *args in calls:
        sp, sr = both(lambda L, a: method(make(L), *a), (name, *args))
        assert sr == sp, (name, args)


def words(letter, n):
    """Weyl group elements to try: each generator (and the invalid
    r0 and r9), pairs, random products and malformed strings."""
    rng = random.Random(f"w{letter}{n}")
    ws = [f"r{i}" for i in range(10)] + [""]
    ws += [f"r{i}*r{j}" for i in range(1, n + 1) for j in range(1, n + 1)][:40]
    for _ in range(20):
        k = rng.randint(3, 7)
        ws.append("*".join(f"r{rng.randint(1, max(n, 1))}" for _ in range(k)))
    ws += ["r1*rx", "r9*rx", "rx", "r1*r2*r1*r2", "r2*r1*r1*r2"]
    ws += ["r1*r2*r2*r1", "r1*r1*r2*r2"]
    return ws


@pytest.mark.parametrize("letter,n", TYPES, ids=[f"{t}{n}" for t, n in TYPES])
def test_weyl_group(letter, n):
    def make(L):
        return L["weyl_group"].WeylGroup(f"{letter}{n}")

    sp, sr = both(lambda L: printed(L, make(L)))
    assert sr == sp
    if sp[0] != "ok":
        return
    calls = [("generators",), ("group_order",), ("group_name",), ("coxeter_diagram",)]
    for w in words(letter, n):
        calls.append(("matrix_form", w))
        # SymPy's first reflection of E is not orthogonal: its powers never
        # reach the identity, and element_order never returns.
        if not (letter == "E" and "1" in w[1::3]):
            calls.append(("element_order", w))
    calls += [("delete_doubles", list(w[1::3])) for w in words(letter, n)[:30]]
    for name, *args in calls:
        sp, sr = both(lambda L, a: method(make(L), *a), (name, *args))
        if letter == "E" and name == "matrix_form":
            sp = corrected_weyl_matrix(n, args[0], sp, norm)
        if letter == "G" and name == "element_order":
            sp = corrected_g2_element_order(args[0], sp, norm)
        assert sr == sp, (name, args)


CARTAN_TYPE_ARGUMENTS = [
    (3,),
    ("",),
    ("Ax",),
    (" A3",),
    ("A 3",),
    ("a3",),
    ("A-1",),
    ("Q3",),
    (["A"],),
    (["A", "3"],),
    (["A", 3.5],),
    (("A", 3),),
    ([3, 3],),
    ("A03",),
    ("A",),
    (["A", 10**100],),
    ("A3",),
    (["B", 2],),
    (["C", 3.9],),
    ("D4",),
    ("E6",),
    ("E8",),
    ("F4",),
    ("G2",),
    ("E5",),
    ("F3",),
    ("G3",),
    ("Z3",),
    (["Z", -1],),
    ("A0",),
    ("B0",),
    ([],),
    (None,),
    (("A", 2),),
    ("A1__0",),
    ("A  +3",),
    ("A3", "ignored"),
    (),
]


@pytest.mark.parametrize(
    "args",
    CARTAN_TYPE_ARGUMENTS,
    ids=[repr(a[0]) if len(a) == 1 else repr(a) for a in CARTAN_TYPE_ARGUMENTS],
)
def test_cartan_type_arguments(args):
    def make(L):
        value = L["cartan_type"].CartanType(*args)
        return None if value is None else (str(value), value.rank())

    sp, sr = both(make)
    assert sr == sp


def test_instances_and_classes():
    for L in (SYMPY, BELA):
        ct = L["cartan_type"]
        a, b = ct.CartanType("A3"), ct.CartanType("A4")
        # The instances have no arguments: equal, with their own ranks.
        assert a == b and hash(a) == hash(b)
        assert (a.rank(), b.rank(), a.series) == (3, 4, "A")
        assert a != ct.CartanType("B4")
        m = ct.Standard_Cartan("A", 2)
        assert (m.rank(), m.series) == (2, "A")
        assert [k.__name__ for k in type(a).__mro__[:3]] == [
            "TypeA",
            "Standard_Cartan",
            "Atom",
        ]
        assert a.is_Atom and a.atoms() == {a} and a.free_symbols == set()
        for letter, rank in SERIES_RANKS:
            first, second = series(L, letter)(rank), series(L, letter)(rank)
            assert first == second and hash(first) == hash(second)
            assert first.args == second.args == ()
    sp, sr = both(lambda L: L["top"].latex(L["cartan_type"].CartanType("G2")))
    assert sr == sp
    sp, sr = both(lambda L: L["root_system"].RootSystem("E5").all_roots())
    assert sr == sp
    sp, sr = both(lambda L: L["cartan_type"].CartanType("A3").simple_root(1.5))
    assert sr == sp


@pytest.mark.parametrize("letter", "ABCD")
def test_large_group_orders(letter):
    for n in (12, 20, 30, 64):
        sp, sr = both(
            lambda L, t: L["weyl_group"].WeylGroup(t).group_order(), f"{letter}{n}"
        )
        assert sr == sp


def test_cartan_type_generator_signature():
    actual = BELA["cartan_type"].CartanType_generator.__call__
    expected = SYMPY["cartan_type"].CartanType_generator.__call__
    assert str(inspect.signature(actual)) == str(inspect.signature(expected))


def test_cartan_type_generator_call_errors():
    def run(L):
        generator = L["cartan_type"].CartanType_generator
        errors = []
        for fn in (lambda: generator(1), lambda: generator()("A3", rank=2)):
            try:
                fn()
            except TypeError as error:
                errors.append(str(error))
        return errors

    assert run(BELA) == run(SYMPY)


@pytest.mark.parametrize("L", [SYMPY, BELA], ids=["sympy", "sympy_bela"])
def test_cartan_type_generator_copy_and_pickle(L):
    factory = L["cartan_type"].CartanType_generator()
    for copied in (copy.copy(factory), copy.deepcopy(factory)):
        assert copied("A3").n == 3
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(factory, protocol))
        assert restored("A3").n == 3


def _brief(action):
    try:
        return "value", str(action())
    except Exception as error:  # noqa: BLE001 - compare the exception
        return type(error).__name__, str(error)


COPIED = [
    pytest.param(
        lambda L, letter=letter, rank=rank: series(L, letter)(rank),
        id=f"{letter}-{rank}",
    )
    for letter, rank in [
        ("A", 3),
        ("B", 3),
        ("C", 3),
        ("D", 4),
        ("E", 6),
        ("F", 4),
        ("G", 2),
    ]
]
COPIED += [
    pytest.param(
        lambda L: L["cartan_type"].Standard_Cartan("A", 3), id="Standard_Cartan"
    ),
    pytest.param(lambda L: L["root_system"].RootSystem("A3"), id="RootSystem"),
]


@pytest.mark.parametrize("make", COPIED)
def test_copy_and_pickle_preserve_source_constructor_errors(make):
    a, b = make(BELA), make(SYMPY)
    for function in (copy.copy, copy.deepcopy):
        assert _brief(lambda f=function: f(a)) == _brief(lambda f=function: f(b))
    for protocol in range(6):
        assert _brief(lambda p=protocol: pickle.loads(pickle.dumps(a, p))) == _brief(
            lambda p=protocol: pickle.loads(pickle.dumps(b, p))
        )


@pytest.mark.parametrize("L", [SYMPY, BELA], ids=["sympy", "sympy_bela"])
def test_equal_live_peer_does_not_pin_a_state_cycle(L):
    peer = series(L, "A")(3)
    value = series(L, "A")(3)
    value.n = [value]
    reference = weakref.ref(value)
    del value
    gc.collect()
    assert reference() is None
    assert peer.n == 3


@pytest.mark.parametrize(
    "letter,values",
    [
        ("A", [0, 1, 1.5]),
        ("B", [1, 2, 2.5]),
        ("C", [2, 3, 3.5]),
        ("D", [2, 3, 3.5]),
        ("E", [5, 6, 7.5, 9]),
        ("F", [3, 4, 4.0]),
        ("G", [1, 2, 2.0]),
    ],
)
def test_constructor_validation_and_no_coercion(letter, values):
    def run(L, value):
        try:
            instance = series(L, letter)(value)
            return instance.n, type(instance.n).__name__, instance.series
        except Exception as error:  # noqa: BLE001 - record constructor outcomes
            return type(error).__name__, str(error)

    for value in values:
        assert run(BELA, value) == run(SYMPY, value)


def test_user_basic_root_override_exception_propagates():
    class UserIndexError(IndexError):
        pass

    error = UserIndexError("original callback")

    class UserType(series(BELA, "A")):
        def basic_root(self, i, j):
            raise error

    with pytest.raises(UserIndexError) as caught:
        UserType(3).simple_root(1)
    assert caught.value is error
