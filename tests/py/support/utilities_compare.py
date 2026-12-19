"""Run a ``sympy.utilities`` function and its ``sympy_bela.utilities`` twin
and compare what they return: values, container types, the order of
items, exceptions, and (for generators) every item as yielded and the
list built from them (which shows SymPy's reuse of one mutable list)."""

import itertools

import sympy
import sympy_bela.sympy as sympy_bela

LIMIT = 400


def snap(x):
    """``x`` as nested plain data, keeping container types; expressions by
    ``str``."""
    if isinstance(x, (sympy.Basic, sympy_bela.Basic)):
        return ("expr", type(x).__name__, str(x))
    if isinstance(x, dict):
        return (type(x).__name__, [(snap(k), snap(v)) for k, v in x.items()])
    if isinstance(x, (set, frozenset)):
        return (type(x).__name__, sorted(map(repr, map(snap, x))))
    if isinstance(x, (list, tuple)):
        return (type(x).__name__, [snap(i) for i in x])
    if isinstance(x, (int, float, str, bool, type(None))):
        return x
    if hasattr(x, "__next__"):
        return ("iterator", [snap(i) for i in itertools.islice(x, LIMIT)])
    return ("object", type(x).__name__)


def outcome(module, name, args, kwargs):
    f = getattr(module, name)
    try:
        r = f(*args, **kwargs)
    except Exception as e:  # noqa: BLE001 - the exception is the result
        return ("raise", type(e).__name__)
    if not hasattr(r, "__next__"):
        return ("value", snap(r))
    items, each = [], []
    try:
        for x in itertools.islice(r, LIMIT):
            items.append(x)
            each.append(snap(x))
    except Exception as e:  # noqa: BLE001
        each.append(("raise", type(e).__name__))
    return ("iter", each, [snap(x) for x in items])


def sympy_args(args):
    """The SymPy versions of sympy_bela expressions in ``args``."""

    def conv(a):
        if isinstance(a, sympy_bela.Basic):
            return sympy.sympify(str(a))
        if isinstance(a, list):
            return [conv(i) for i in a]
        if isinstance(a, tuple):
            return tuple(conv(i) for i in a)
        return a

    return conv(args)


def check(module_name, name, *args, **kwargs):
    import importlib

    sp = importlib.import_module(f"sympy.utilities.{module_name}")
    rs = importlib.import_module(f"sympy_bela.utilities.{module_name}")
    want = outcome(sp, name, sympy_args(args), kwargs)
    got = outcome(rs, name, args, kwargs)
    assert got == want, (name, args, kwargs, got, want)
