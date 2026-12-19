"""satisfiable, the DPLL solvers, pl_true, entails, PropKB, the CNF classes
and DIMACS loading, against SymPy.

SymPy numbers the predicates in hash order, so which model comes first
depends on PYTHONHASHSEED; bela numbers them in sorted order, which is what
SymPy does with PYTHONHASHSEED=0 for these cases. Model lists are compared
as sets here so that the test does not depend on the seed.
"""

import importlib

import pytest
import sympy
import sympy.assumptions.cnf
import sympy.logic.algorithms.dpll
import sympy.logic.inference
import sympy.logic.utilities.dimacs
import sympy_bela.sympy as sympy_bela
import sympy_bela.sympy.assumptions.cnf as _bela_sympy_assumptions_cnf  # noqa: F401 - load the submodule
import sympy_bela.sympy.logic.algorithms.dpll as _bela_sympy_logic_algorithms_dpll  # noqa: F401 - load the submodule
import sympy_bela.sympy.logic.inference as _bela_sympy_logic_inference  # noqa: F401 - load the submodule
import sympy_bela.sympy.logic.utilities.dimacs as _bela_sympy_logic_utilities_dimacs  # noqa: F401 - load the submodule
from compat_imports import import_compat
from module_namespace import public

MODULES = {
    sympy: (
        sympy.logic.inference,
        sympy.logic.algorithms.dpll,
        sympy.assumptions.cnf,
        sympy.logic.utilities.dimacs,
    ),
    sympy_bela: (
        sympy_bela.logic.inference,
        sympy_bela.logic.algorithms.dpll,
        sympy_bela.assumptions.cnf,
        sympy_bela.logic.utilities.dimacs,
    ),
}

CASES = [
    "satisfiable(A & ~B)",
    "satisfiable(A & ~A)",
    "satisfiable(True)",
    "satisfiable(true)",
    "satisfiable(false)",
    "models(satisfiable(Equivalent(A, B), all_models=True))",
    "models(satisfiable(A >> B, all_models=True))",
    "models(satisfiable(Xor(A, B, C), all_models=True))",
    "models(satisfiable((A | B) & (~B | C) & (C >> ~A), all_models=True))",
    "models(satisfiable(ITE(A, B, C) & Nand(B, C), all_models=True))",
    "models(satisfiable(A ^ A, all_models=True))",
    "satisfiable((A | B) & (A >> B), algorithm='dpll')",
    "satisfiable(Equivalent(A, B) & ~A, algorithm='dpll')",
    "satisfiable(x > 0, algorithm='dpll')",
    "valid(A >> (B >> A))",
    "valid(A | B)",
    "entails(C, [A >> B, B >> C, A])",
    "entails(A >> B)",
    "pl_true(A & B, {A: True})",
    "pl_true(A & B & (~A | ~B), {A: True}, deep=True)",
    "pl_true((C >> A) >> (B >> A), {C: True}, deep=True)",
    "pl_true(42)",
    "literal_symbol(~A)",
    "literal_symbol(A | B)",
    "kb_clauses([x | y, y])",
    "dpll([A | B, ~A | C], [A, B, C], {})",
    "find_pure_symbol([A, B, C], [~A | ~B, ~B | ~C, C | A])",
    "find_unit_clause([A | B | C, B | ~C, A | ~B], {A: True})",
    "unit_propagate([A | B, ~A | C, ~C | B, A], A)",
    "find_pure_symbol_int_repr([1, 2, 3], [{-1, -2}, {-2, -3}, {3, 1}])",
    "find_unit_clause_int_repr([{1, 2, 3}, {2, -3}, {1, -2}], {1: True})",
    "unit_propagate_int_repr([{1, 2}, {-1, 3}, {-3, 2}, {1}], 1)",
    "dpll_satisfiable(load('1 -2 3\\n-1 2\\n2 3\\n-3'))",
    "load('1 2 \\n 3')",
    "CNF.CNF_to_cnf(CNF.to_CNF(Xor(A, B) | Implies(C, A)))",
    "sorted(sorted(map(str, c)) for c in CNF.to_CNF(Equivalent(A, B, C)).clauses)",
    "to_NNF(ITE(A, B, ~C))",
]


def namespace(M):
    ns = public(M, "__")
    for mod in MODULES[M]:
        ns.update(public(mod, "__"))
    ns.update({k: M.Symbol(k) for k in "ABCxy"})

    def kb_clauses(sentences):
        kb = ns["PropKB"]()
        for s in sentences:
            kb.tell(s)
        return kb.clauses

    def models(gen):
        return sorted(sorted(map(str, m.items())) if m else str(m) for m in gen)

    ns.update(kb_clauses=kb_clauses, models=models)
    return ns


def run(M, c):
    try:
        r = eval(c, namespace(M))
        if isinstance(r, dict):
            return repr(sorted((M.srepr(k), v) for k, v in r.items()))
        if isinstance(r, M.Basic):
            return M.srepr(r)
        return repr(r)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    if src == "satisfiable(true)":
        # #30715: retain the old typed outcome, but adopt master's built-in
        # bool key for the empty satisfying model (not symbolic S.true).
        assert run(sympy, src) == "[('true', True)]"
        assert run(sympy_bela, src) == "[('True', True)]"
    else:
        assert run(sympy_bela, src) == run(sympy, src)


def modules(lib):
    return (
        import_compat(lib),
        importlib.import_module(f"{lib}.assumptions.satask"),
        importlib.import_module(f"{lib}.assumptions.cnf"),
    )


def outcome(function, *args, **kwargs):
    try:
        return ("value", function(*args, **kwargs))
    except Exception as exc:  # noqa: BLE001 -- compare arbitrary public exceptions
        return (type(exc).__name__, str(exc), getattr(exc, "name", None))


@pytest.mark.parametrize("data", [[], [set()], [{0}], [set(), {0}], [{1}], [{1}, {-1}]])
@pytest.mark.parametrize("all_models", [False, True])
def test_mutable_encoded_solver_edges(data, all_models):
    results = []
    for name in ["sympy", "sympy_bela"]:
        lib, _, cnf = modules(name)
        solver = importlib.import_module(f"{name}.logic.inference").satisfiable
        encoded = cnf.EncodedCNF(data, {lib.Symbol("x"): 1})

        def solve(solver=solver, encoded=encoded):
            answer = solver(encoded, all_models=all_models)
            return list(answer) if all_models else answer

        result = outcome(solve)
        results.append(str(result))
    assert results[0] == results[1]
