"""Round-four core reference cases (positive results for every descriptor)."""

from _native_case_types import E

CASES = [
    ("Add.matches", *([E("x+y"), E("x+y")], {})),
    ("Mul.matches", *([E("x*y"), E("x*y")], {})),
    ("Pow.matches", *([E("x**2"), E("x**2")], {})),
    ("Atom.matches", *([E("x"), E("x")], {})),
    ("Wild.matches", *([E("Wild('w')"), E("Wild('w')")], {})),
    ("Basic.refine", *([E("x")], {})),
    ("Infinity.floor", *([E("oo")], {})),
    ("Infinity.ceiling", *([E("oo")], {})),
    ("NegativeInfinity.floor", *([E("-oo")], {})),
    ("NegativeInfinity.ceiling", *([E("-oo")], {})),
    ("NaN.floor", *([E("nan")], {})),
    ("NaN.ceiling", *([E("nan")], {})),
    ("Number.gcd", *([E("Rational(2,3)"), E("Rational(4,9)")], {})),
    ("Number.lcm", *([E("Rational(2,3)"), E("Rational(4,9)")], {})),
    ("Rational.gcd", *([E("Rational(2,3)"), E("Rational(4,9)")], {})),
    ("Rational.lcm", *([E("Rational(2,3)"), E("Rational(4,9)")], {})),
    ("Number.cofactors", *([E("6"), E("9")], {})),
    ("Number.invert", *([E("3"), 7], {})),
    ("Expr.invert", *([E("3"), 7], {})),
    ("Rational.limit_denominator", *([E("Rational(7,3)"), 2], {})),
    ("Expr.as_powers_dict", *([E("x+y")], {})),
    ("Mul.as_powers_dict", *([E("x*y**2")], {})),
    ("NegativeInfinity.as_powers_dict", *([E("-oo")], {})),
    ("Expr.as_ordered_terms", *([E("y+x**2+x")], {})),
    ("Mul.as_ordered_factors", *([E("y*x**2")], {})),
    ("Derivative.doit", *([E("Derivative(sin(x),x)")], {})),
    ("Subs.doit", *([E("Subs(x+y,x,2)")], {})),
    ("UnevaluatedExpr.doit", *([E("UnevaluatedExpr(x+y)")], {})),
    ("Derivative.as_finite_difference", *([E("Derivative(x**2,x)")], {})),
    ("as_Basic", *([E("x")], {})),
    ("decompose_power", *([E("x**(2/3)")], {})),
    ("decompose_power_rat", *([E("x**(2/3)")], {})),
    ("factor_nc", *([E("x**2+2*x+1")], {})),
    ("expand_2arg", *([E("2*(x+y)")], {})),
]

# Fuzz: unknown Boolean-Piecewise commutativity is not a polynomial generator.
CASES += [("Expr.as_ordered_terms", [E("-1-Piecewise((0, p), (True, True))")], {})]
