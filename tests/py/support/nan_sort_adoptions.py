"""Exact reviewed SymPy master #30344 outcomes (pinned 33ba4758383a).

Original inputs stay exercised; callers also assert the old 1.14 error.
"""

# Matrix/root heuristics intentionally retain Python-literal -1 provenance.
# All three full ordered outcomes agree with the pinned NaN.sort_key method.
LITERAL_EIGEN_VALUES = {
    "none": [(False, "nan"), (False, "nan"), (True, "-1")],
    "before": [(False, "Integer(-1)"), (False, "nan"), (False, "nan"), (True, "-1")],
    "after": [(False, "nan"), (False, "nan"), (True, "-1"), (False, "Integer(-1)")],
}
MATRIX_EXPECTATIONS = {
    "Matrix([[nan, 0], [0, 1]]).eigenvects()": "[(nan, 1, [MutableDenseMatrix([[Integer(1)], [Integer(0)]])]), (Integer(1), 1, [MutableDenseMatrix([[Integer(0)], [Integer(1)]])])]",
}

INTEGRAL_EXPECTATIONS = {
    "integrate(x*besseli(zoo,x),x)": "nan",
    "integrate(cos(x*x*zoo),x)": "nan",
}

# Bela declines where a step of manualintegrate meets a coefficient without a sign. SymPy
# raises TypeError (docs/known-differences/
# manualintegrates-trig-substitution-compares-non-real-coefficients-with-0.md).
NAN_COEFFICIENT_INTEGRALS = {
    "integrate(besseli(0,zoo*x),x)": "Integral(besseli(Integer(0), Mul(zoo, Symbol('x'))), Tuple(Symbol('x')))",
    "integrate(besselk(0,binomial(-1,x)*x),x)": "Integral(besselk(Integer(0), Mul(zoo, Symbol('x'))), Tuple(Symbol('x')))",
}

EXPRESSION_EXPECTATIONS = {
    "gcd_terms(1 - exp(-2*LambertW(2)) + zoo*exp(-2*LambertW(nan)))": "Mul(Add(zoo, Mul(Integer(-1), exp(Mul(Integer(2), LambertW(nan)))), Mul(exp(Mul(Integer(2), LambertW(nan))), exp(Mul(Integer(2), LambertW(Integer(2)))))), exp(Mul(Integer(-1), Integer(2), LambertW(nan))), exp(Mul(Integer(-1), Integer(2), LambertW(Integer(2)))))",
    "together(1 - exp(-2*LambertW(2)) + zoo*exp(-2*LambertW(nan)))": "Mul(Add(zoo, Mul(Integer(-1), exp(Mul(Integer(2), LambertW(nan)))), Mul(exp(Mul(Integer(2), LambertW(nan))), exp(Mul(Integer(2), LambertW(Integer(2)))))), exp(Mul(Integer(-1), Integer(2), LambertW(nan))), exp(Mul(Integer(-1), Integer(2), LambertW(Integer(2)))))",
    "gcd_terms(exp(-LambertW(1)) + exp(-LambertW(nan)) + 2)": "Mul(Add(exp(LambertW(Integer(1))), Mul(Integer(2), exp(LambertW(nan)), exp(LambertW(Integer(1)))), exp(LambertW(nan))), exp(Mul(Integer(-1), LambertW(nan))), exp(Mul(Integer(-1), LambertW(Integer(1)))))",
}

PRINT_EXPECTATIONS = {
    ("FiniteSet(nan,Float('0.0'))", "str"): "{nan, 0.0}",
    ("FiniteSet(nan,Float('0.0'))", "latex"): "\\left\\{\\text{NaN}, 0.0\\right\\}",
    ("FiniteSet(nan,Float('0.0'))", "pretty"): "{nan, 0.0}",
    ("FiniteSet(Float('1.0'),nan)", "str"): "{nan, 1.0}",
    ("FiniteSet(Float('1.0'),nan)", "latex"): "\\left\\{\\text{NaN}, 1.0\\right\\}",
    ("FiniteSet(Float('1.0'),nan)", "pretty"): "{nan, 1.0}",
    ("FiniteSet(Float('-1.0',30),nan,x)", "str"): "{nan, -1.0, x}",
    (
        "FiniteSet(Float('-1.0',30),nan,x)",
        "latex",
    ): "\\left\\{\\text{NaN}, -1.0, x\\right\\}",
    ("FiniteSet(Float('-1.0',30),nan,x)", "pretty"): "{nan, -1.0, x}",
}
