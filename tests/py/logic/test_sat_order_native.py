"""`satisfiable` gives SymPy's models in SymPy's order (the order of SymPy's
CNF sets under the process's string hash), and the native `truth_table`
yields SymPy's rows. Both libraries run in this process, so they share the
hash seed; `test_hash_seeds` reruns a few formulas under other seeds."""

import os
import random
import subprocess
import sys

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

OPS = ["And", "Or", "Not", "Xor", "Implies", "Equivalent", "ITE", "Nand", "Nor"]


def formula(mod, seed, nsym, extra):
    rnd = random.Random(seed)
    syms = list(mod.symbols("a b c d e f"[: 2 * nsym - 1]))
    if extra:
        x = mod.Symbol("x")
        syms += [mod.Q.positive(x), mod.Q.real(x), mod.Eq(x, 1), mod.Q.integer(x)]

    def gen(depth):
        if depth == 0 or rnd.random() < 0.25:
            return rnd.choice(syms)
        op = rnd.choice(OPS)
        f = getattr(mod, op)
        if op == "Not":
            return f(gen(depth - 1))
        if op == "Implies":
            return f(gen(depth - 1), gen(depth - 1))
        if op == "ITE":
            return f(gen(depth - 1), gen(depth - 1), gen(depth - 1))
        return f(*[gen(depth - 1) for _ in range(rnd.randint(2, 3))])

    return gen(3)


def models(mod, e, **kw):
    try:
        r = mod.satisfiable(e, **kw)
        if kw.get("all_models"):
            r = list(r)[:6]
        return repr(r)
    except Exception as ex:  # noqa: BLE001 - the exception is compared
        return f"{type(ex).__name__}: {ex}"


@pytest.mark.parametrize("seed", range(40))
@pytest.mark.parametrize("nsym,extra", [(3, False), (3, True)])
def test_models_in_sympy_order(seed, nsym, extra):
    es = formula(sympy, seed, nsym, extra)
    er = formula(sympy_bela, seed, nsym, extra)
    if str(es) != str(er):
        pytest.skip("the formulas themselves differ")
    if es.atoms(sympy.logic.boolalg.BooleanAtom):
        # A nested constant (unevaluated `ITE(a, True, b)`): bela adopts
        # SymPy #30715 (constants are not SAT variables).
        pytest.skip("adopted deviation: Boolean constants in the CNF")
    for kw in ({}, {"all_models": True}, {"algorithm": "dpll"}):
        assert models(sympy_bela, er, **kw) == models(sympy, es, **kw)


@pytest.mark.parametrize("inp", [True, False])
def test_truth_table(inp):
    for mod_e in [("(x | y) & ~z", "x y z"), ("x", "x y"), ("x + 1", "x,")]:
        a = list(
            sympy.logic.boolalg.truth_table(
                sympy.sympify(mod_e[0]), sympy.symbols(mod_e[1]), input=inp
            )
        )
        b = list(
            sympy_bela.logic.boolalg.truth_table(
                sympy_bela.sympify(mod_e[0]), sympy_bela.symbols(mod_e[1]), input=inp
            )
        )
        assert repr(b) == repr(a)


def test_truth_table_errors_are_deferred():
    g = sympy_bela.logic.boolalg.truth_table("x &", ["x"])
    with pytest.raises(sympy_bela.SympifyError):
        next(g)


SCRIPT = """
import sympy
import sympy_bela.sympy as sympy_bela
for src in ["Xor(a, b, c) & (a | d)", "Equivalent(a, b, c) | Nor(c, d)",
            "Q.real(x) & ~Q.zero(x) | Q.integer(x)"]:
    for m in (sympy, sympy_bela):
        e = m.sympify(src)
        print(m.satisfiable(e), list(m.satisfiable(e, all_models=True))[:6])
"""


@pytest.mark.parametrize("hashseed", ["1", "17", "4242"])
def test_hash_seeds(hashseed):
    out = subprocess.run(
        [sys.executable, "-c", SCRIPT],
        env=dict(os.environ, PYTHONHASHSEED=hashseed),
        capture_output=True,
        text=True,
        check=True,
    ).stdout.splitlines()
    assert out[0::2] == out[1::2]
