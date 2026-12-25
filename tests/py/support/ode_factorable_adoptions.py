"""Exact old/master ODE outcomes reviewed for PR #27686 at 33ba4758383a."""

LOCAL_EXPECTATIONS = {
    # pdsolve-returns-a-root-of-a-power.md
    "dsolve(f(x).diff(x) - x**2*f(x), f(x), hint='lie_group')": (
        "\"Equality(Function('f')(Symbol('x')), Mul(Symbol('C1'), Pow(exp(Pow(Symbol('x'), Integer(3))), Rational(1, 3))))\"",
        "\"Equality(Function('f')(Symbol('x')), Mul(Symbol('C1'), exp(Mul(Rational(1, 3), Pow(Symbol('x'), Integer(3))))))\"",
    ),
    "dsolve(f(x).diff(x)**2 - 1, f(x))": (
        "('list', [\"Equality(Function('f')(Symbol('x')), Add(Symbol('C1'), Mul(Integer(-1), Symbol('x'))))\", \"Equality(Function('f')(Symbol('x')), Add(Symbol('C1'), Symbol('x')))\"])",
        "('list', [\"Equality(Function('f')(Symbol('x')), Add(Symbol('C1'), Symbol('x')))\", \"Equality(Function('f')(Symbol('x')), Add(Symbol('C1'), Mul(Integer(-1), Symbol('x'))))\"])",
    ),
    "dsolve(x*(x - 1)*f(x).diff(x, 2) + (S(3)/2 - 2*x)*f(x).diff(x) + 2*f(x), f(x))": (
        "\"Equality(Function('f')(Symbol('x')), Add(Mul(Symbol('C2'), Add(Mul(Integer(-1), Rational(128, 675), Pow(Symbol('x'), Integer(5))), Mul(Rational(32, 27), Pow(Symbol('x'), Integer(4))), Mul(Integer(-1), Rational(32, 9), Pow(Symbol('x'), Integer(3))), Mul(Rational(8, 3), Pow(Symbol('x'), Integer(2))), Mul(Rational(4, 3), Symbol('x')), Integer(1))), Mul(Symbol('C1'), Pow(Symbol('x'), Rational(5, 2)), Add(Mul(Rational(8, 63), Pow(Symbol('x'), Integer(2))), Mul(Integer(-1), Rational(4, 7), Symbol('x')), Integer(1))), Order(Pow(Symbol('x'), Integer(6)), Tuple(Symbol('x'), Integer(0)))))\"",
        "\"Equality(Function('f')(Symbol('x')), Add(Mul(Symbol('C1'), Pow(Symbol('x'), Rational(5, 2)), hyper(TupleArg(Rational(1, 2), Rational(3, 2)), TupleArg(Rational(7, 2)), Symbol('x'))), Mul(Symbol('C2'), hyper(TupleArg(Integer(-2), Integer(-1)), TupleArg(Rational(-3, 2)), Symbol('x')))))\"",
    ),
    "classify_ode(f(x).diff(x, 2) + 3*f(x).diff(x) + 2*f(x) - 4)": (
        "('tuple', ['factorable', 'nth_linear_constant_coeff_undetermined_coefficients', 'nth_linear_constant_coeff_variation_of_parameters', 'nth_linear_constant_coeff_variation_of_parameters_Integral'])",
        "('tuple', ['nth_linear_constant_coeff_undetermined_coefficients', 'nth_linear_constant_coeff_variation_of_parameters', 'nth_linear_constant_coeff_variation_of_parameters_Integral'])",
    ),
    "classify_ode(f(x).diff(x) - exp(f(x) - x), f(x))": (
        "('tuple', ['separable', '1st_exact', '1st_power_series', 'lie_group', 'separable_Integral', '1st_exact_Integral'])",
        "('tuple', ['factorable', 'separable', '1st_exact', '1st_power_series', 'lie_group', 'separable_Integral', '1st_exact_Integral'])",
    ),
}
