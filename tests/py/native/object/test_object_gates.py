"""The recipe gates, side by side with live SymPy: class attributes and
shared class state, classmethods and `cls(...)`, bound methods as values,
live constructor bindings and helper functions (docs/design/
general-capabilities.md, lane recipe)."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela

PAIRS = {
    "sympy": (
        sympy,
        importlib.import_module("sympy.series.gruntz"),
        importlib.import_module("sympy.assumptions.cnf"),
        importlib.import_module("sympy.algebras.quaternion"),
    ),
    "sympy_bela": (
        sympy_bela,
        importlib.import_module("sympy_bela.series.gruntz"),
        importlib.import_module("sympy_bela.assumptions.cnf"),
        importlib.import_module("sympy_bela.algebras.quaternion"),
    ),
}


def run(script):
    out = {}
    for name, mods in PAIRS.items():
        try:
            out[name] = ("ok", script(*mods))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out[name] = (type(e).__name__, str(e))
    assert out["sympy_bela"] == out["sympy"]


def test_class_attributes_and_shared_class_state():
    def script(top, gruntz, cnf, quaternion):
        Q = quaternion.Quaternion
        q = Q(1, 2, 3, 4)
        r = [q._op_priority, Q._op_priority, q.is_commutative]
        saved = Q._op_priority
        Q._op_priority = 12.0
        try:
            r.append(q._op_priority)
        finally:
            Q._op_priority = saved
        q._op_priority = 3.0  # an instance entry shadows the class attribute
        r += [q._op_priority, Q._op_priority, "_op_priority" in vars(q)]
        return r

    run(script)


def test_classmethods_and_construction_through_cls():
    def script(top, gruntz, cnf, quaternion):
        x = top.Symbol("x")

        class Sub(cnf.CNF):
            pass

        s = Sub.from_prop(top.Q.positive(x))
        t = s.from_prop(top.Q.even(x))  # through an instance: still the class
        return [type(s).__name__, type(t).__name__, len(t.clauses)]

    run(script)
