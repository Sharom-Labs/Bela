"""`PropKB`'s methods, `conjuncts`/`disjuncts` and the `dpll` helpers as
shared native operations, compared with live SymPy in this process (the
two share the string hash seed, so set orders agree where bela's objects
hash as SymPy's)."""

import importlib

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from inequality_display import display_expected


def inference(mod):
    return importlib.import_module(mod.__name__ + ".logic.inference")


def dpll(mod):
    return importlib.import_module(mod.__name__ + ".logic.algorithms.dpll")


def kb_history(mod):
    I = inference(mod)
    a, b, c, d = mod.symbols("A B C D")
    kb = I.PropKB()
    out = [kb.ask(a >> b), kb.ask(a >> (b >> a))]
    kb.tell(a & b)
    out += [kb.clauses, kb.ask(a), kb.ask(c)]
    kb.tell(b >> c)
    out += [kb.clauses, kb.ask(c), kb.ask(~c)]
    kb.tell((a | d) & (c | ~d))
    out += [kb.clauses, len(kb.clauses_)]
    kb.retract(a & b)
    out += [kb.clauses, kb.ask(c)]
    out.append(kb.tell(a))
    out.append(kb.retract(d))
    out.append(type(kb.clauses_).__name__)
    out.append(isinstance(kb, I.KB))
    out.append(I.PropKB(a & ~b).clauses)
    return [repr(x) for x in out]


def test_propkb_history():
    assert kb_history(sr) == kb_history(sp)


def test_propkb_subclass_and_clauses_attribute():
    for mod in (sp, sr):
        I = inference(mod)
        a, b = mod.symbols("A B")

        class Logged(I.PropKB):
            pass

        kb = Logged(a | b)
        kb.clauses_.add(b)
        assert kb.ask(b) is True
        kb.retract(b)
        assert kb.clauses == [a | b]


@pytest.mark.parametrize(
    "text",
    ["A & B & C", "A | B | ~C", "A", "x > 1", "Q.positive(x) & (A | B)", "True"],
)
@pytest.mark.parametrize("name", ["conjuncts", "disjuncts"])
def test_junctions(name, text):
    got = []
    for mod in (sp, sr):
        f = getattr(importlib.import_module(mod.__name__ + ".logic.boolalg"), name)
        r = f(mod.sympify(text))
        got.append((type(r).__name__, sorted(map(str, r))))
    assert display_expected(__name__, got[0]) == got[1]


@pytest.mark.parametrize("value", [None, 1, "A & B", [1]])
def test_junctions_of_other_values(value):
    got = []
    for mod in (sp, sr):
        f = importlib.import_module(mod.__name__ + ".logic.boolalg").conjuncts
        try:
            r = f(value)
            got.append((type(r).__name__, sorted(map(repr, r))))
        except Exception as e:  # noqa: BLE001 - compared
            got.append((type(e).__name__, str(e)))
    assert got[0] == got[1]


def int_cases():
    return [
        ("find_pure_symbol_int_repr", ({1, 2, 3}, [{1, -2}, {-2, -3}, {3, 1}])),
        ("find_pure_symbol_int_repr", ([3, 1, 2], [{-1, -2}, {-2, -3}, {3, 1}])),
        ("find_pure_symbol_int_repr", ({4, 8, 16}, [{4, -8}, {-16, 8}, {16, 4}])),
        ("find_unit_clause_int_repr", ([{1, 2, 3}, {2, -3}, {1, -2}], {1: True})),
        ("unit_propagate_int_repr", ([{1, 2}, {-1, 3}, {-3, 2}, {1}], 1)),
        ("unit_propagate_int_repr", ([{9, 1, -17, 33, 2, 41}], 17)),
        ("pl_true_int_repr", ({1, -2}, {1: False, 2: False})),
        ("pl_true_int_repr", ({1, 2}, {})),
        ("dpll_int_repr", ([{1, -2}, {2, 3}, {-3, -1}], {1, 2, 3}, {})),
        ("dpll_int_repr", ([{1}, {-1}], {1}, {})),
    ]


@pytest.mark.parametrize("name,args", int_cases())
def test_int_repr_helpers(name, args):
    got = [repr(getattr(dpll(mod), name)(*args)) for mod in (sp, sr)]
    assert got[0] == got[1]


def test_expression_helpers():
    def run(mod):
        D = dpll(mod)
        a, b, c = mod.symbols("A B C")
        return [
            D.find_pure_symbol([a, b, c], [a | ~b, ~b | ~c, c | a]),
            D.find_unit_clause([a | b | c, b | ~c, a | ~b], {a: True}),
            D.unit_propagate([a | b, ~a | c, ~c | b, a], a),
            D.dpll([a | b, ~a], [a, b], {}),
            D.dpll([a | b, ~a, ~b], [a, b], {}),
        ]

    assert repr(run(sr)) == repr(run(sp))


@pytest.mark.parametrize("w", [1 << 100, -(1 << 63)])
def test_integer_dpll_literals_are_not_machine_words(w):
    from sympy_bela.sympy.logic.algorithms import dpll

    clauses = [{-w, 2}]
    assert dpll.unit_propagate_int_repr(clauses, w) == [{2}]
    assert dpll.unit_propagate_int_repr(clauses=clauses, s=w) == [{2}]
    variable = abs(w)
    assert dpll.find_pure_symbol_int_repr(
        symbols={variable}, unknown_clauses=[{-variable}]
    ) == (variable, False)
    assert dpll.find_unit_clause_int_repr([{-variable}], {}) == (variable, False)
    assert dpll.pl_true_int_repr({-variable}, {variable: False}) is True
    assert dpll.dpll_int_repr([{-variable}], {variable}, {}) == {variable: False}


def test_unit_propagation_respects_a_live_clause_list():
    d = dpll(sr)
    clauses = []

    class ExtendingClause(set):
        def __contains__(self, literal):
            clauses.append({-literal, 3})
            return super().__contains__(literal)

    clauses.append(ExtendingClause({-1, 2}))
    assert d.unit_propagate_int_repr(clauses, 1) == [{2}, {3}]
