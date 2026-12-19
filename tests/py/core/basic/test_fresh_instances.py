"""Object identity and attributes of user classes, as SymPy 1.14's.

``Basic.__new__`` isn't cached in SymPy: each construction of a user class
makes a new object with attributes of its own, while a container keeps the
object it was given (``Tuple(h)[0] is h``). The cached constructors
(``Symbol``, function applications, ``Add``) return the cached object until
``clear_cache()``. Each case runs on both engines and compares a summary of
identities and attribute values.
"""

import copy
import gc
import hashlib
import importlib
import inspect
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from reference_outcome import expected_outcome

NONE = "<none>"


def attr(o, name="a"):
    return getattr(o, name, NONE)


def clear_cache(M):
    importlib.import_module(M.__name__ + ".core.cache").clear_cache()


def classes(M):
    class Holder(M.Basic):
        pass

    class Term(M.Expr):
        pass

    class Tagged(M.Basic):
        def __new__(cls, *args):
            obj = M.Basic.__new__(cls, *args)
            obj.tag = [str(args[0])]
            return obj

    class Slotted(M.Basic):
        __slots__ = ()

    class MySym(M.Symbol):
        pass

    class F(M.Function):
        pass

    return Holder, Term, Tagged, Slotted, MySym, F


def setup(M, case):
    tag = "".join(ch for ch in case if ch.isalnum())
    syms = M.symbols(f"x_{tag} y_{tag} z_{tag}")
    return (*syms, *classes(M))


def repeated(M):
    x, _y, _z, Holder, *_ = setup(M, "repeated")
    h1 = Holder(x)
    h1.a = 1
    h2 = Holder(x)
    return (h1 is h2, attr(h2), h1 == h2, hash(h1) == hash(h2))


def repeated_tagged(M):
    x, _y, _z, _Holder, _Term, Tagged, *_ = setup(M, "repeated_tagged")
    t1 = Tagged(x)
    t1.tag.append("more")
    t2 = Tagged(x)
    return (t1 is t2, t2.tag, t1.tag)


def repeated_slotted(M):
    x, _y, _z, _Holder, _Term, _Tagged, Slotted, *_ = setup(M, "repeated_slotted")
    return Slotted(x) is Slotted(x)


def repeated_term(M):
    x, _y, _z, _Holder, Term, *_ = setup(M, "repeated_term")
    a = Term(x)
    a.a = 1
    return (Term(x) is a, attr(Term(x)))


def tuple_args(M):
    x, _y, _z, Holder, *_ = setup(M, "tuple_args")
    h1 = Holder(x)
    h1.a = 1
    h2 = Holder(x)
    h2.a = 2
    return (
        M.Tuple(h1)[0] is h1,
        M.Tuple(h2)[0] is h2,
        attr(M.Tuple(h1)[0]),
        attr(M.Tuple(h2)[0]),
    )


def tuple_before_second(M):
    x, _y, _z, Holder, *_ = setup(M, "tuple_before_second")
    h1 = Holder(x)
    h1.a = 1
    t1 = M.Tuple(h1)
    h2 = Holder(x)
    h2.a = 2
    t2 = M.Tuple(h2)
    return (t1[0] is h1, t2[0] is h2, t1 is t2, attr(t1[0]), attr(t2[0]))


def held_by_container(M):
    x, y, _z, Holder, *_ = setup(M, "held_by_container")
    t = M.Tuple(Holder(x), y)
    t[0].a = 5
    gc.collect()
    return (attr(t[0]), t[0] is t[0])


def set_in_new_held(M):
    x, _y, _z, _Holder, _Term, Tagged, *_ = setup(M, "set_in_new_held")
    t = M.Tuple(Tagged(x))
    gc.collect()
    return t[0].tag


def nested(M):
    x, y, _z, Holder, *_ = setup(M, "nested")
    h = Holder(x)
    h.a = 1
    p = Holder(h, y)
    q = Holder(Holder(x), y)
    return (p.args[0] is h, q.args[0] is h, attr(q.args[0]), attr(p.args[0]))


def add_args(M):
    x, y, _z, _Holder, Term, *_ = setup(M, "add_args")
    t1 = Term(x)
    t1.a = 1
    e1 = t1 + y
    (a1,) = [a for a in e1.args if isinstance(a, Term)]
    return (a1 is t1, attr(a1))


def function_args(M):
    x, _y, _z, _Holder, Term, *_ = setup(M, "function_args")
    t1 = Term(x)
    t1.a = 1
    s1 = M.sin(t1)
    return (s1.args[0] is t1, attr(s1.args[0]))


def subs(M):
    x, y, z, Holder, *_ = setup(M, "subs")
    h = Holder(x)
    h.a = 1
    h2 = h.subs(x, y)
    h3 = h2.subs(y, x)
    return (attr(h2), h3 is h, attr(h3), h3 == h, h.subs(z, y) is h)


def xreplace(M):
    x, y, z, Holder, *_ = setup(M, "xreplace")
    h = Holder(x)
    h.a = 1
    h2 = h.xreplace({x: y}).xreplace({y: x})
    return (h2 is h, attr(h2), h.xreplace({z: y}) is h)


def func_rebuild(M):
    x, _y, _z, Holder, _Term, Tagged, *_ = setup(M, "func_rebuild")
    h = Holder(x)
    h.a = 1
    g = Tagged(x)
    g.tag.append(1)
    h2, g2 = h.func(*h.args), g.func(*g.args)
    return (h2 is h, attr(h2), g2 is g, g2.tag)


def container_subs(M):
    x, y, z, Holder, *_ = setup(M, "container_subs")
    h = Holder(x)
    h.a = 1
    t = M.Tuple(h, y).subs(y, z)
    return (t[0] is h, attr(t[0]))


def pickled(M):
    x, _y, _z, Holder, *_ = setup(M, "pickled")
    globals()["Holder"] = Holder  # picklable by name
    Holder.__qualname__ = "Holder"
    h = Holder(x)
    h.a = 1
    h2 = pickle.loads(pickle.dumps(h))
    return (h2 is h, attr(h2), h2 == h)


def copied(M):
    x, _y, _z, Holder, *_ = setup(M, "copied")
    h = Holder(x)
    h.a = [1]
    c1, c2, c3 = copy.copy(h), copy.deepcopy(h), h.copy()
    return (c1 is h, attr(c1), c2 is h, attr(c2), c3 is h, attr(c3))


def clear_cache_holder(M):
    x, _y, _z, Holder, *_ = setup(M, "clear_cache_holder")
    h = Holder(x)
    h.a = 1
    t = M.Tuple(h)
    clear_cache(M)
    return (Holder(x) is h, t[0] is h, attr(t[0]))


def symbol_subclass(M):
    *_, MySym, _F = setup(M, "symbol_subclass")
    a = MySym("s_symbol_subclass")
    a.a = 1
    b = MySym("s_symbol_subclass")
    return (a is b, attr(b))


def symbol_subclass_clear_cache(M):
    *_, MySym, _F = setup(M, "symbol_subclass_clear_cache")
    a = MySym("s_symbol_subclass_clear_cache")
    a.a = 1
    e = a + 1
    clear_cache(M)
    b = MySym("s_symbol_subclass_clear_cache")
    (held,) = [q for q in e.args if q != 1]
    return (a is b, attr(b), held is a, attr(held))


def symbol_clear_cache(M):
    a = M.Symbol("q_symbol_clear_cache")
    clear_cache(M)
    return M.Symbol("q_symbol_clear_cache") is a


def function_subclass_clear_cache(M):
    x, *_, F = setup(M, "function_subclass_clear_cache")
    a = F(x)
    a.a = 1
    clear_cache(M)
    b = F(x)
    return (a is b, attr(b))


def function_subclass(M):
    x, *_, F = setup(M, "function_subclass")
    a = F(x)
    a.a = 1
    b = F(x)
    return (a is b, attr(b))


def symbol_subclass_temporary(M):
    # SymPy's cache holds the symbol, attributes and all.
    *_, MySym, _F = setup(M, "symbol_subclass_temporary")
    MySym("s_symbol_subclass_temporary").a = 1
    gc.collect()
    return attr(MySym("s_symbol_subclass_temporary"))


def undefined_function(M):
    x, *_ = setup(M, "undefined_function")
    f = M.Function("f_undefined_function")
    g = M.Function("f_undefined_function")
    return (f is g, f(x) is g(x), type(f(x)) is f)


def undefined_function_attribute(M):
    x, *_ = setup(M, "undefined_function_attribute")
    f = M.Function("f_undefined_function_attribute")
    a = f(x)
    a.a = 1
    return attr(f(x))


def undefined_function_clear_cache(M):
    f = M.Function("f_undefined_function_clear_cache")
    clear_cache(M)
    return f is M.Function("f_undefined_function_clear_cache")


def tuple_repeated(M):
    x, y, *_ = setup(M, "tuple_repeated")
    return M.Tuple(x, y) is M.Tuple(x, y)


def add_clear_cache(M):
    x, y, _z, _Holder, Term, *_ = setup(M, "add_clear_cache")
    t1 = Term(x)
    e1 = t1 + y
    clear_cache(M)
    t2 = Term(x)
    e2 = t2 + y
    (a2,) = [a for a in e2.args if isinstance(a, Term)]
    return (e1 is e2, a2 is t2)


def singletons(M):
    S = M.S
    return (S.One is M.Integer(1), S.Half is M.Rational(1, 2), S.Zero is M.Integer(0))


def dict_lookup(M):
    x, _y, _z, Holder, *_ = setup(M, "dict_lookup")
    h = Holder(x)
    h2 = Holder(x)
    return (h2 in {h: 1}, {h: 1}[h2])


CASES = {
    f.__name__: f
    for f in [
        repeated,
        repeated_tagged,
        repeated_slotted,
        repeated_term,
        tuple_args,
        tuple_before_second,
        held_by_container,
        set_in_new_held,
        nested,
        add_args,
        function_args,
        subs,
        xreplace,
        func_rebuild,
        container_subs,
        pickled,
        copied,
        clear_cache_holder,
        symbol_subclass,
        symbol_subclass_clear_cache,
        symbol_subclass_temporary,
        symbol_clear_cache,
        function_subclass,
        function_subclass_clear_cache,
        undefined_function,
        undefined_function_attribute,
        undefined_function_clear_cache,
        tuple_repeated,
        add_clear_cache,
        singletons,
        dict_lookup,
    ]
}

# Where bela still differs (the class of an undefined function across
# clear_cache()).
KNOWN = {
    "undefined_function_clear_cache": "one undefined function class per "
    "head, so that type(f(x)) is f for every f made",
}


def run(M, name):
    try:
        return repr(CASES[name](M))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize(
    "name",
    [
        pytest.param(n, marks=pytest.mark.xfail(reason=KNOWN[n], strict=True))
        if n in KNOWN
        else n
        for n in CASES
    ],
)
def test_same_as_sympy(name, sympy_reference):
    # The case's source joins the key: an edited case is asked again.
    src = hashlib.sha256(inspect.getsource(CASES[name]).encode()).hexdigest()
    key = f"fresh_instances:{name}:{src}"
    expected = expected_outcome(sympy_reference, key, lambda: run(sympy, name))
    assert run(sympy_bela, name) == expected
