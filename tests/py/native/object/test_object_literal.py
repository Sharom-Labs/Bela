"""`sympy.assumptions.cnf.Literal` on the object model (content keys,
docs/design/general-capabilities.md A2.4), side by side with live SymPy,
and natively from C (`_obj_construct`)."""

import copy
import importlib
import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

PAIRS = {
    "sympy": (importlib.import_module("sympy.assumptions.cnf"), sympy),
    "sympy_bela": (importlib.import_module("sympy_bela.assumptions.cnf"), sympy_bela),
}


def run(script):
    out = {}
    for name, mods in PAIRS.items():
        try:
            out[name] = ("ok", script(*mods))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out[name] = (type(e).__name__, str(e))
    assert out["sympy_bela"] == out["sympy"]
    return out["sympy"]


def test_construction_and_text():
    def script(cnf, top):
        x, y = top.symbols("x y")
        a = cnf.Literal(top.Q.even(x))
        r = [str(a), repr(a), str(cnf.Literal(~top.Q.even(x)))]
        r += [cnf.Literal(a) is a, str(cnf.Literal(a, True)), str(~a), str(~~a)]
        r += [str(a.arg), a.is_Not, sorted(vars(a)), type(a).__name__]
        r.append(str(cnf.Literal(x | y)))
        o = cnf.OR(a, cnf.Literal(y))
        r.append(str(cnf.Literal(o, True)))
        return r

    run(script)


def test_equality_hash_and_containers():
    def script(cnf, top):
        x = top.Symbol("x")
        a, b = cnf.Literal(top.Q.even(x)), cnf.Literal(top.Q.even(x))
        n = cnf.Literal(top.Q.even(x), True)
        r = [a == b, a != n, hash(a) == hash(b), len({a, b, n}), {a: 1}[b]]
        r += [frozenset([a]) == frozenset([b]), len({frozenset([a]), frozenset([b])})]
        r += [len({a, n} & {b}), len({a, n} - {b}), {b} <= {a, n}]
        r.append(observe(lambda: a == 5))
        return r

    run(script)


def observe(f):
    try:
        return ("ok", f())
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


def test_rcall_subclass_copy_pickle():
    def script(cnf, top):
        x, y = top.symbols("x y")
        a = cnf.Literal(top.Q.even, True)
        r = [str(a.rcall(x)), type(a.rcall(x)).__name__]

        class Sub(cnf.Literal):
            pass

        s = Sub(top.Q.even(y))
        r += [type(s).__name__, str(s), type(~s).__name__, str(s.rcall(x))]
        c = copy.copy(s)
        r += [c == s, c is not s, copy.deepcopy(s) == s]
        for protocol in range(2, 6):
            p = pickle.loads(pickle.dumps(cnf.Literal(x), protocol))
            r.append(str(p))
        return r

    run(script)


def test_cnf_through_literals():
    def script(cnf, top):
        x, y = top.symbols("x y")
        c = cnf.CNF.from_prop((top.Q.even(x) | top.Q.odd(y)) & top.Q.even(x))
        return sorted(str(sorted(map(str, cl))) for cl in c.clauses)

    run(script)


@pytest.mark.parametrize("protocol", [0, 1])
def test_low_protocols_like_source(protocol):
    def script(cnf, top):
        p = pickle.loads(pickle.dumps(cnf.Literal(top.Symbol("x")), protocol))
        return str(p)

    run(script)
