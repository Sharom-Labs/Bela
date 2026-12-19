"""Tiny test-only rational-function algebra over Q for identity certificates.

A polynomial is a sparse dict from sorted (name, exponent) monomials to
Fraction coefficients. No production symbolic algorithms are used.
"""

from fractions import Fraction

from support.certificates.rational_integral_certificates import dyadic


def add(a, b):
    result = dict(a)
    for monomial, coefficient in b.items():
        result[monomial] = result.get(monomial, Fraction(0)) + coefficient
        if not result[monomial]:
            del result[monomial]
    return result


def mul(a, b):
    result = {}
    for am, ac in a.items():
        for bm, bc in b.items():
            powers = dict(am)
            for name, power in bm:
                powers[name] = powers.get(name, 0) + power
            monomial = tuple(sorted(powers.items()))
            result = add(result, {monomial: ac * bc})
    return result


def diff(a, variable):
    result = {}
    for monomial, coefficient in a.items():
        powers = dict(monomial)
        power = powers.get(variable, 0)
        if power:
            if power == 1:
                del powers[variable]
            else:
                powers[variable] -= 1
            result[tuple(sorted(powers.items()))] = coefficient * power
    return result


class RationalFunction:
    def __init__(self, numerator=0, denominator=None):
        if isinstance(numerator, RationalFunction):
            self.n, self.d = numerator.n, numerator.d
        else:
            self.n = (
                numerator
                if isinstance(numerator, dict)
                else ({(): Fraction(numerator)} if numerator else {})
            )
            self.d = {(): Fraction(1)} if denominator is None else denominator
        if not self.d:
            raise ZeroDivisionError("zero polynomial denominator")

    def __add__(self, other):
        other = RationalFunction(other)
        return RationalFunction(
            add(mul(self.n, other.d), mul(other.n, self.d)), mul(self.d, other.d)
        )

    __radd__ = __add__

    def __neg__(self):
        return RationalFunction({m: -c for m, c in self.n.items()}, self.d)

    def __sub__(self, other):
        return self + -RationalFunction(other)

    def __mul__(self, other):
        other = RationalFunction(other)
        return RationalFunction(mul(self.n, other.n), mul(self.d, other.d))

    __rmul__ = __mul__

    def __truediv__(self, other):
        other = RationalFunction(other)
        return RationalFunction(mul(self.n, other.d), mul(self.d, other.n))

    def __pow__(self, n):
        if n < 0:
            return (RationalFunction(1) / self) ** -n
        result, base = RationalFunction(1), self
        while n:
            if n % 2:
                result *= base
            base *= base
            n //= 2
        return result

    def derivative(self, variable):
        return RationalFunction(
            add(
                mul(diff(self.n, variable), self.d),
                {m: -c for m, c in mul(self.n, diff(self.d, variable)).items()},
            ),
            mul(self.d, self.d),
        )

    def is_zero(self):
        return not self.n

    def __eq__(self, other):
        return (self - other).is_zero()


def rational_form(expression):
    name = expression.func.__name__
    if expression.is_Integer:
        return RationalFunction(int(expression))
    if expression.is_Rational:
        return RationalFunction(Fraction(int(expression.p), int(expression.q)))
    if expression.is_Float:
        return RationalFunction(dyadic(expression))
    if expression.is_Symbol:
        return RationalFunction({((expression.name, 1),): Fraction(1)})
    if name == "Add":
        return sum((rational_form(a) for a in expression.args), RationalFunction())
    if name == "Mul":
        result = RationalFunction(1)
        for a in expression.args:
            result *= rational_form(a)
        return result
    if name == "Pow" and expression.exp.is_Integer:
        return rational_form(expression.base) ** int(expression.exp)
    raise ValueError(f"Not rational: {expression}")


def rational_log_derivative(expression, variable):
    name = expression.func.__name__
    if name == "Add":
        return sum(
            (rational_log_derivative(a, variable) for a in expression.args),
            RationalFunction(),
        )
    if name == "log":
        argument = rational_form(expression.args[0])
        return argument.derivative(variable) / argument
    if name == "Mul":
        coefficient, logs = RationalFunction(1), []
        for arg in expression.args:
            try:
                coefficient *= rational_form(arg)
            except ValueError:
                logs.append(arg)
        if logs:
            if len(logs) != 1 or not coefficient.derivative(variable).is_zero():
                raise ValueError("Not a constant-coefficient logarithmic term")
            return coefficient * rational_log_derivative(logs[0], variable)
    return rational_form(expression).derivative(variable)


class LogarithmicForm:
    """Formal rational functions plus linear logs; never use log(a*b) rules."""

    def __init__(self, rational=0, logs=()):
        self.rational = RationalFunction(rational)
        self.logs = []
        for argument, coefficient in logs:
            for index, (old_argument, old_coefficient) in enumerate(self.logs):
                if argument == old_argument:
                    self.logs[index] = old_argument, old_coefficient + coefficient
                    break
            else:
                self.logs.append((argument, coefficient))

    def __add__(self, other):
        return LogarithmicForm(self.rational + other.rational, self.logs + other.logs)

    def __mul__(self, other):
        if self.logs and other.logs:
            raise ValueError("Products of logarithms are not supported")
        return LogarithmicForm(
            self.rational * other.rational,
            [(a, c * other.rational) for a, c in self.logs]
            + [(a, c * self.rational) for a, c in other.logs],
        )

    def __eq__(self, other):
        difference = self + LogarithmicForm(
            -other.rational, [(a, -c) for a, c in other.logs]
        )
        return difference.rational.is_zero() and all(
            c.is_zero() for _, c in difference.logs
        )


def logarithmic_form(expression):
    name = expression.func.__name__
    if name == "Add":
        result = LogarithmicForm()
        for arg in expression.args:
            result = result + logarithmic_form(arg)
        return result
    if name == "Mul":
        result = LogarithmicForm(1)
        for arg in expression.args:
            result = result * logarithmic_form(arg)
        return result
    if name == "log":
        return LogarithmicForm(
            0, [(rational_form(expression.args[0]), RationalFunction(1))]
        )
    return LogarithmicForm(rational_form(expression))
