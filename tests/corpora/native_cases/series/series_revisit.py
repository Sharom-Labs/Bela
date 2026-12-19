"""Portable function heads and moderate-overhead sequence methods."""

from _native_case_types import FH, ST, E, T

CASES = [
    ("SeqFormula.coeff_mul", [E("SeqFormula(n**2,(n,0,oo))"), 2], {}),
    ("SeqFormula.coeff_mul", [E("SeqFormula(n,(n,1,5))"), E("x")], {}),
    (
        "SeqPer.coeff_mul",
        [ST("series.sequences.sequence", (1, 2), (E("n"), 0, E("oo"))), 3],
        {},
    ),
    (
        "SeqPer.coeff_mul",
        [ST("series.sequences.sequence", (1, 2), (E("n"), 0, 5)), E("x")],
        {},
    ),
    (
        "EmptySequence.coeff_mul",
        [ST("series.sequences.sequence", [], (E("n"), 0, E("oo"))), 3],
        {},
    ),
    ("heuristics", [E("sin(x)/x"), E("x"), 0, T("+")], {}),
    ("heuristics", [E("x+sin(x)"), E("x"), 0, T("-")], {}),
    ("heuristics", [E("2*cos(x)"), E("x"), 0, T("+")], {}),
    ("exp_re", [E("diff(f(x),x)-f(x)"), FH("g(k)"), E("k")], {}),
    ("exp_re", [E("diff(diff(f(x),x),x)+diff(f(x),x)"), FH("g(k)"), E("k")], {}),
    ("hyper_re", [E("diff(f(x),x)-f(x)"), FH("g(k)"), E("k")], {}),
    ("hyper_re", [E("diff(diff(f(x),x),x)-x*f(x)"), FH("g(k)"), E("k")], {}),
    ("simpleDE", [E("exp(x)"), E("x"), FH("g(x)"), 2], {}),
    ("simpleDE", [E("sin(x)"), E("x"), FH("g(x)"), 2], {}),
]

CASES += [
    ("SeqBase.coeff_mul", [E("SeqFormula(n,(n,0,oo))"), coeff], {})
    for coeff in [1, 0, 2, E("x")]
]

CASES += [
    (
        "solve_de",
        [E("exp(x)"), E("x"), E("diff(f(x),x)-f(x)"), 1, FH("f(k)"), E("k")],
        {},
    ),
    (
        "solve_de",
        [E("exp(x)"), E("x"), E("diff(f(x),x)-f(x)"), None, FH("f(k)"), E("k")],
        {},
    ),
    (
        "solve_de",
        [
            E("log(1+x)"),
            E("x"),
            E("(x+1)*diff(diff(f(x),x),x)+diff(f(x),x)"),
            2,
            FH("f(k)"),
            E("k"),
        ],
        {},
    ),
    (
        "solve_de",
        [E("sin(x)"), E("x"), E("diff(diff(f(x),x),x)+f(x)"), 2, FH("f(k)"), E("k")],
        {},
    ),
]
