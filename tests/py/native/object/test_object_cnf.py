"""`sympy.assumptions.cnf.CNF` on the object model: its clause set is a
real Python set (`object::set`), so every result, including set iteration
order, is CPython's. Compared with live SymPy through hash-order-free
observations (sorted text), plus identity and aliasing."""

import copy
import pickle

import sympy
import sympy.assumptions.cnf as reference
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.assumptions.cnf as ours

BOTH = [(reference, sympy), (ours, sympy_bela)]


def clauses(cnf):
    return sorted(sorted(str(lit) for lit in clause) for clause in cnf.clauses)


def run(script):
    out = []
    for m, top in BOTH:
        try:
            out.append(("ok", script(m, top)))
        except Exception as e:  # noqa: BLE001 - the exception is the observation
            out.append((type(e).__name__, str(e)))
    assert out[0] == out[1]


def test_construction_add_and_algebra():
    def script(m, top):
        x = top.Symbol("x")
        Q = top.Q
        a = m.CNF.from_prop(Q.positive(x) & ~Q.zero(x))
        b = m.CNF.from_prop(Q.positive(x) | Q.even(x))
        r = [clauses(a), clauses(b), clauses(a._and(b)), clauses(a._or(b))]
        c = m.CNF()
        r.append([type(c.clauses).__name__, len(c.clauses)])
        c.extend([Q.positive(x), Q.prime(x)])
        r.append(clauses(c))
        r.append(sorted(str(p) for p in c.all_predicates()))
        alias = c.clauses
        c &= b
        r.append([alias is c.clauses, clauses(c)])
        d = c.copy()
        r.append([d.clauses is c.clauses, d.clauses == c.clauses, type(d).__name__])
        return r

    run(script)


def test_init_keeps_the_callers_set_and_falsy_values():
    def script(m, top):
        s = {frozenset({1})}
        cnf = m.CNF(s)
        empty = m.CNF(frozenset())
        cnf.add_clauses({frozenset({2})})
        return [cnf.clauses is s, sorted(map(sorted, s)), type(empty.clauses).__name__]

    run(script)


def test_hooks_subclasses_and_copies():
    def script(m, top):
        class Sub(m.CNF):
            pass

        x = top.Symbol("x")
        s = Sub.from_prop(top.Q.real(x))
        r = [type(s).__name__, clauses(s)]
        c = copy.deepcopy(s)
        p = pickle.loads(pickle.dumps(m.CNF({frozenset({1, 2})})))
        r += [clauses(c), sorted(map(sorted, p.clauses))]
        return r

    run(script)


def test_errors():
    def script(m, top):
        r = []
        for f in [
            lambda: m.CNF().add_clauses([1]),
            lambda: m.CNF()._or(3),
            lambda: m.CNF(5),
        ]:
            try:
                f()
                r.append("ok")
            except Exception as e:  # noqa: BLE001
                r.append((type(e).__name__, str(e)))
        return r

    run(script)
