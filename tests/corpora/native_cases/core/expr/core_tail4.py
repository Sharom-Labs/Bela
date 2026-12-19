"""Modulo's evaluator must return the partially evaluated remainder."""

from _native_case_types import C, E, P

CASES = [
    ("Mod.eval", [C("Mod"), E(p), E(q)], {})
    for p, q in [
        ("5", "3"),
        ("-5", "3"),
        ("5", "-3"),
        ("x", "y"),
        ("x+2", "x"),
        ("2*x", "4*x"),
        ("nan", "2"),
        ("oo", "3"),
        ("0", "x"),
        ("3/2", "1"),
        ("sin(x)", "2"),
        ("Mod(x,2)", "4"),
        ("x", "0"),
    ]
]
CASES += [
    ("check_convergence", [E(p), E(q), E("n")], {})
    for p, q in [
        ("n", "n**2"),
        ("n**2", "n"),
        ("n", "2*n"),
        ("n", "n+2"),
        ("-n", "n+3"),
        ("1", "1"),
        ("x*n+1", "y*n+2"),
        ("n+x", "n+y"),
        ("2*n+x", "2*n+y"),
        ("1.0*n+1", "n+2"),
        ("0", "1"),
        ("1", "0"),
        ("0", "0"),
        ("sin(n)", "n"),
    ]
]
CASES += [
    ("check_convergence", [p, q, E("n")], {})
    for p, q in [(P("n+x"), P("n+y")), (P("n"), E("n+1")), (E("n"), P("n+1"))]
]
