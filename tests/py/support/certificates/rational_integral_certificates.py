"""Independent exact arithmetic for rational/logarithmic primitives (tests only).

No symbolic differentiation, evalf, integration or library rational arithmetic.
Floats are their actual stored dyadics, not decimal string approximations.
"""

from fractions import Fraction


def dyadic(value):
    sign, mantissa, exponent, _ = value._mpf_
    return (-1 if sign else 1) * Fraction(int(mantissa)) * Fraction(2) ** int(exponent)


def rational_jet(expression, values, variable):
    """Exact value and first derivative by rational forward-mode arithmetic."""
    if expression.is_Integer:
        return Fraction(int(expression)), Fraction(0)
    if expression.is_Rational:
        return Fraction(int(expression.p), int(expression.q)), Fraction(0)
    if expression.is_Float:
        return dyadic(expression), Fraction(0)
    if expression.is_Symbol:
        return Fraction(values[expression]), Fraction(expression == variable)
    name = expression.func.__name__
    if name == "Add":
        pairs = [rational_jet(arg, values, variable) for arg in expression.args]
        return tuple(sum((p[i] for p in pairs), Fraction(0)) for i in (0, 1))
    if name == "Mul":
        value, derivative = Fraction(1), Fraction(0)
        for arg in expression.args:
            a, da = rational_jet(arg, values, variable)
            value, derivative = value * a, derivative * a + value * da
        return value, derivative
    if name == "Pow" and expression.exp.is_Integer:
        a, da = rational_jet(expression.base, values, variable)
        n = int(expression.exp)
        return a**n, n * a ** (n - 1) * da if n else Fraction(0)
    raise ValueError(f"Not a rational expression: {expression}")


def logarithmic_derivative(expression, values, variable):
    """Exact derivative, without evaluating any logarithms.

    Products containing a log must have x-independent rational coefficients.
    This deliberately rejects unsupported certificates, never approximates.
    """
    name = expression.func.__name__
    if name == "Add":
        return sum(
            (logarithmic_derivative(a, values, variable) for a in expression.args),
            Fraction(0),
        )
    if name == "log":
        value, derivative = rational_jet(expression.args[0], values, variable)
        return derivative / value
    if name == "Mul":
        rational = Fraction(1)
        logarithms = []
        for arg in expression.args:
            try:
                value, derivative = rational_jet(arg, values, variable)
            except ValueError:
                logarithms.append(arg)
            else:
                if derivative:
                    # A purely rational product is handled below. A nonconstant
                    # coefficient times log is not in this certificate class.
                    return rational_jet(expression, values, variable)[1]
                rational *= value
        if logarithms:
            if len(logarithms) != 1:
                raise ValueError("Nonlinear logarithmic certificate")
            return rational * logarithmic_derivative(logarithms[0], values, variable)
    return rational_jet(expression, values, variable)[1]
