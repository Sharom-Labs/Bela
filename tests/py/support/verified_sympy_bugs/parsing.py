"""Reviewed verified-bug data: parsing. Pure-moved from the shared ledger."""

# Wolfram documents --expr as PreDecrement[expr]. SymPy's FullForm
# fallback accepts the explicit forms but its shorthand parser raises.
# Literal outcomes were captured only from that independently defined spelling.
PREDECREMENT_CORRECTIONS = {
    ("parse_mathematica.predecrement", text): (
        ("KeyError", "'--'"),
        ("ok", right),
    )
    for text, right in (
        ("--0", "Function('PreDecrement')(Integer(0))"),
        ("--1", "Function('PreDecrement')(Integer(1))"),
        ("--x", "Function('PreDecrement')(Symbol('x'))"),
        ("--10", "Function('PreDecrement')(Integer(10))"),
        (
            "z - --x",
            "Add(Symbol('z'), Mul(Integer(-1), Function('PreDecrement')(Symbol('x'))))",
        ),
        (
            "--3 + ArcSin[x/x]",
            "Add(Function('PreDecrement')(Integer(3)), Mul(Rational(1, 2), pi))",
        ),
        (
            "Sinh[1] - 10 - --2",
            "Add(Mul(Integer(-1), Function('PreDecrement')(Integer(2))), Integer(-10), sinh(Integer(1)))",
        ),
        ("--(2/3)", "Function('PreDecrement')(Rational(2, 3))"),
        ("--Tan[2]", "Function('PreDecrement')(tan(Integer(2)))"),
        ("--z", "Function('PreDecrement')(Symbol('z'))"),
        ("(--x)^3", "Pow(Function('PreDecrement')(Symbol('x')), Integer(3))"),
        ("--(1/Pi)", "Function('PreDecrement')(Pow(pi, Integer(-1)))"),
    )
}
