"""`dict`/`list` subclasses (`Layout::DictSubclass`/`ListSubclass`):
`sympy.series.gruntz.SubsSet(dict)` against live SymPy, and a C-created
SubsSet exported as a real dict subclass with its items and attributes."""

import copy
import importlib
import pickle

import sympy
import sympy_bela.sympy as sympy_bela

# `sympy.series.gruntz` is also a function of `sympy.series`, so the
# modules are imported by name.
reference = importlib.import_module("sympy.series.gruntz")
ours = importlib.import_module("sympy_bela.series.gruntz")

PAIRS = [(ours, sympy_bela), (reference, sympy)]


def run(script):
    out = []
    for m, top in PAIRS:
        try:
            out.append(("ok", script(m, top)))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out.append((type(e).__name__, str(e)))
    assert out[0] == out[1]


def test_dict_behaviour_and_dummies():
    def script(m, top):
        x = top.Symbol("x")
        s = m.SubsSet()
        d = s[top.exp(x)]
        r = [type(s).__mro__[1] is dict, isinstance(d, top.Dummy), s[top.exp(x)] is d]
        r += [len(s), list(s) == [top.exp(x)], vars(s) == {"rewrites": {}}]
        r.append(repr(s).startswith("{exp(x): _Dummy_") and repr(s).endswith("}, {}"))
        e = d + x
        r.append(str(s.do_subs(e)))
        return r

    run(script)


def test_meets_union_copy():
    def script(m, top):
        x = top.Symbol("x")
        a, b = m.SubsSet(), m.SubsSet()
        da, db = a[top.exp(x)], b[top.exp(-x)]
        b[top.exp(x)]
        b.rewrites[db] = 1 / b[top.exp(x)]
        r = [a.meets(b), a.meets(m.SubsSet())]
        u, exps = a.union(b, db + x)
        r += [len(u), exps == db + x, type(u).__name__, u is not a]
        r.append(str(next(iter(u.rewrites.values())).subs(da, x)))
        c = a.copy()
        r += [type(c).__name__, dict(c) == dict(a), c.rewrites is not a.rewrites]
        return r

    run(script)


def test_python_semantics_of_the_subclass():
    def script(m, top):
        s = m.SubsSet()
        s[1] = 2
        log = []

        class Sub(m.SubsSet):
            def __setitem__(self, k, v):
                log.append(k)
                super().__setitem__(k, v)

        t = Sub()
        t[top.Symbol("y")]
        c = copy.copy(s)
        p = pickle.loads(pickle.dumps(s))
        return [
            log == [top.Symbol("y")],
            dict(c),
            vars(c),
            dict(p),
            vars(p),
            s == {1: 2},
        ]

    run(script)
