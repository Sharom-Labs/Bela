"""Put a solution of pdsolve into its equation.

Independent of the check in the engine: the arbitrary functions become
concrete ones, and the equation is evaluated at points where the variables
have either sign.
"""

import sympy_bela.sympy as s
from sympy_bela.sympy.core.function import AppliedUndef

x, y, z, t, a, b, c, k = s.symbols("x y z t a b c k")
u, f, g = s.symbols("u f g", cls=s.Function)
U, W = u(x, y), u(x, y, z)
VALUES = {a: s.Rational(13, 10), b: s.Rational(7, 10), c: s.Rational(9, 20), k: 2}
POINTS = [(0.7, 0.4, 0.9), (1.2, -0.6, 0.5), (-0.8, 1.1, -0.3), (-0.5, -0.9, 1.3)]


def concrete(e, sign=1):
    """The arbitrary functions as given ones, from the inside out."""
    for _ in range(4):
        names = {}
        for h in e.atoms(AppliedUndef):
            if h.func != u:
                head, *rest = h.args
                names[h] = 2 + s.sin(head) / 3 + head**2 / 9
                names[h] += sum(s.cos(r) / 2 + head * r / 5 for r in rest)
                if sign < 0 and h.func not in (f, g):
                    names[h] = -2 - names[h]
        if not names:
            break
        e = e.xreplace(names).doit()
    return e


def residuals(equation, solution, function):
    """The equation at the points, for constants and arbitrary functions of
    either sign."""
    return [
        r
        for sign in (1, -1)
        for r in signed_residuals(equation, solution, function, sign)
    ]


def signed_residuals(equation, solution, function, sign):
    """The equation at the points; for a relation, on its level sets."""
    variables = function.args
    equation = concrete(equation).subs(VALUES)
    solution = concrete(solution, sign).subs(VALUES)
    constants = sorted(solution.free_symbols - set(variables), key=str)
    solution = solution.subs(
        {c_: sign * (0.6 + 0.8 * i) for i, c_ in enumerate(constants)}
    )
    value = s.Dummy("value")
    explicit = solution.lhs == function and not solution.rhs.has(function)
    relation = (solution.lhs - solution.rhs).subs(function, value)
    out = []
    for i, point in enumerate(POINTS):
        at = dict(zip(variables, point))
        if explicit:
            residual = equation.subs(function, solution.rhs).doit().subs(at)
        else:
            at[value] = 0.8 + 0.1 * i
            slope = relation.diff(value).subs(at)
            slopes = {
                function.diff(v): -relation.diff(v).subs(at) / slope for v in variables
            }
            residual = equation.xreplace(slopes).subs(function, value).subs(at)
        out.append(complex(s.N(residual)))
    return out


def check(equation, function=U):
    solutions = s.pdsolve(equation, function)
    solutions = solutions if isinstance(solutions, list) else [solutions]
    for solution in solutions:
        assert max(map(abs, residuals(equation, solution, function))) < 1e-8, solution
    return solutions
