"""Multiple dispatch against SymPy's ``sympy.multipledispatch``: signature
ordering, ambiguity detection and its warning, resolution through the MRO,
fallback on ``MDNotImplementedError``, docstrings and error messages. Each
case runs the same code against both packages and compares the results."""

import inspect
import pickle
import warnings

import pytest
import sympy.multipledispatch as smd
import sympy.multipledispatch.conflict as sconf
import sympy.multipledispatch.dispatcher as sdisp
import sympy.multipledispatch.utils as sutils
import sympy_bela.sympy.multipledispatch as rmd
import sympy_bela.sympy.multipledispatch.conflict as rconf
import sympy_bela.sympy.multipledispatch.dispatcher as rdisp
import sympy_bela.sympy.multipledispatch.utils as rutils


class A:
    pass


class B(A):
    pass


class C(A):
    pass


class D(B, C):
    pass


class E:
    pass


SIGNATURE_SETS = [
    [[A], [B], [C], [D], [E]],
    [[A, A], [A, B], [B, A], [B, B], [A, E]],
    [[object, object], [object, int], [int, object], [int, int]],
    [[A, B], [B, A], [A, C], [C, A]],
    [[object], [int], [bool], [float], [str]],
    [[A, A, A], [B, A, A], [A, B, A], [A, A, B], [D, D, D]],
    [[A], [A, A], [], [B, A]],
]


@pytest.mark.parametrize("sigs", SIGNATURE_SETS)
def test_conflict(sigs):
    assert rconf.ordering(sigs) == sconf.ordering(sigs)
    as_sets = {frozenset(p) for p in sconf.ambiguities(sigs)}
    assert {frozenset(p) for p in rconf.ambiguities(sigs)} == as_sets
    for a in map(tuple, sigs):
        for b in map(tuple, sigs):
            for f in ("supercedes", "consistent", "ambiguous", "edge"):
                assert getattr(rconf, f)(a, b) == getattr(sconf, f)(a, b), (f, a, b)


@pytest.mark.parametrize(
    "sigs",
    [[[A]], [[A], [B]], [[A, B], [B, A]], [[A, C], [B, A]], [[object], [type]]],
)
def test_super_signature(sigs):
    assert rconf.super_signature(sigs) == sconf.super_signature(sigs)


def test_utils():
    for L in ([1, (2, 3)], [1, 2], [(1, 2), (3, 4), 5], []):
        assert rutils.expand_tuples(L) == sutils.expand_tuples(L)
    edges = {1: (2, 3), 2: (3,), 4: (1,), 5: ()}
    assert rutils._toposort(edges) == sutils._toposort(edges)
    with pytest.raises(ValueError, match="Input has cycles"):
        rutils._toposort({1: (2,), 2: (1,)})
    d = {"a": (1, 2), "b": (2, 3), "c": ()}
    assert rutils.reverse_dict(d) == sutils.reverse_dict(d)
    names = ["Alice", "Bob", "Charlie", "Dan", "Edith", "Frank"]
    assert rutils.groupby(len, names) == sutils.groupby(len, names)


def _build(md, disp):
    """A dispatcher with overlapping signatures, docstrings and a fallback."""
    f = disp.Dispatcher("f", doc="The doc of f")

    def one(x, y):
        """Docstring one"""
        return "one"

    def two(x, y):
        """Docstring two"""
        return "two"

    def three(x, y):
        return "three"

    def odd(x, y):
        if x % 2:
            raise disp.MDNotImplementedError()
        return "even"

    f.add((object, object), one)
    f.add((A, A), two)
    f.add((B, A), three)
    f.add((int, object), odd)
    f.add(((float, str), object), three)
    return f


ARGS = [(1, 2), (2, 2), (A(), A()), (B(), A()), (D(), C()), (1.0, A()), ("s", 1)]


@pytest.mark.parametrize("args", ARGS)
def test_dispatcher_calls(args):
    rf, sf = _build(rmd, rdisp), _build(smd, sdisp)
    assert rf(*args) == sf(*args)
    types = tuple(map(type, args))
    assert rf.dispatch(*types).__name__ == sf.dispatch(*types).__name__
    assert [g.__name__ for g in rf.dispatch_iter(*types)] == [
        g.__name__ for g in sf.dispatch_iter(*types)
    ]


def test_dispatcher_state():
    rf, sf = _build(rmd, rdisp), _build(smd, sdisp)
    assert rf.ordering == sf.ordering
    assert list(rf.funcs) == list(sf.funcs)
    assert rf.__doc__ == sf.__doc__
    assert str(rf) == str(sf) == repr(rf)
    assert rf.name == rf.__name__ == "f"
    assert rf._help(A(), A()) == sf._help(A(), A())


def _message(f, *args):
    try:
        f(*args)
    except Exception as e:  # noqa: BLE001 - compare whatever is raised
        return type(e).__name__, str(e)
    return None


def test_errors():
    gs = {}
    for mod in (rdisp, sdisp):
        f = mod.Dispatcher("g")

        def give_up(x, mod=mod):
            raise mod.MDNotImplementedError()

        f.add((float,), give_up)
        gs[mod] = f
    rg, sg = gs[rdisp], gs[sdisp]
    assert _message(rg, 1.0) == _message(sg, 1.0)
    assert _message(rg, "x") == _message(sg, "x")
    assert _message(lambda: rg.add((1,), abs)) == _message(lambda: sg.add((1,), abs))
    assert _message(lambda: rg.source(1)) == _message(lambda: sg.source(1))


def _warning(conf, disp):
    f = disp.Dispatcher("h")
    f.add((A, B), lambda x, y: 1)
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        f.add((B, A), lambda x, y: 2)
    assert w[0].category is conf.AmbiguityWarning
    return str(w[0].message)


def test_ambiguity_warning():
    assert _warning(rconf, rdisp) == _warning(sconf, sdisp)


def test_annotations_and_methods():
    for disp in (rdisp, sdisp):
        f = disp.Dispatcher("f")

        @f.register()
        def g(x: int, y: float):
            return "ann"

        assert f(1, 2.0) == "ann"
        assert disp.MethodDispatcher.get_func_annotations(lambda self, x: x) is None

        class K:
            m = disp.MethodDispatcher("m")

            @m.register(int)
            def _int(self, x):
                return ("int", x)

        assert K().m(3) == ("int", 3)


def test_pickle():
    f = rdisp.Dispatcher("p")
    f.add((int,), abs)
    g = pickle.loads(pickle.dumps(f))
    assert g(-3) == 3
    assert g.ordering == [(int,)]


def test_public_registration_preserves_real_function_metadata_and_invalidates_cache():
    dispatcher = rdisp.Dispatcher("select")

    def first(value: int, *, marker=None):
        """Actual caller metadata, not a synthesized signature."""
        return "first"

    signature = inspect.signature(first)
    assert dispatcher.register(int)(first) is first
    assert inspect.signature(first) == signature
    assert first.__name__ == "first"
    assert first.__doc__ == "Actual caller metadata, not a synthesized signature."
    assert dispatcher(1) == "first"

    def second(value):
        return "second"

    assert dispatcher.register(int)(second) is second
    assert dispatcher.dispatch(int) is second
    assert dispatcher(1) == "second"


def test_public_exact_dispatch_distinguishes_same_named_actual_classes():
    first = type("SameName", (), {})
    second = type("SameName", (), {})
    dispatcher = rdisp.Dispatcher("select")

    def one(value):
        return 1

    def two(value):
        return 2

    dispatcher.add((first,), one)
    dispatcher.add((second,), two)
    assert dispatcher.dispatch(first) is one
    assert dispatcher.dispatch(second) is two
    assert dispatcher(first()) == 1
    assert dispatcher(second()) == 2
