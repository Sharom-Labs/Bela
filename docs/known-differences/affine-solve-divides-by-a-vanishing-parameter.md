# Affine solvers lose the zero-coefficient fiber

In SymPy 1.14.0, with unrestricted `a, x = symbols('a x')`,
`solveset(a*x - 1, x)` and `solve(a*x - 1, x)` return `{1/a}` and
`[1/a]`, respectively. Substituting `a=0` produces `zoo`, not the
empty solution set: the original equation specializes to `-1=0`.
Likewise, the returned `{0}` for `solveset(a*x, x)` is incomplete
at `a=0`, where every finite complex number solves the equation.
The off-zero formulas follow directly by division and are valid for
nonreal as well as real nonzero coefficients.

sympy-Bela's `solveset` preserves the original affine predicate in a
`ConditionSet` when it cannot unconditionally divide by this coefficient.
Scoped assumptions can establish nonvanishing, as can expressions such
as reciprocals and exponentials.

List-valued `solve` returns the plain root, as SymPy does:
`solve(a*x + b, x)` is `[-b/a]`, which holds where `a` isn't zero. For
one equation in one unknown, `solve(a*x + b, x, bela={"conditions": True})`
gives the condition too: its `.result` is `[-b/a]` and its `.conditions`
contains `Ne(a, 0)`. This applies to compound coefficients as well as
symbols, and to a single equation passed in a list. There is a condition
only when the coefficient can vanish on its defined domain and the
constant term is not identically zero: `x = 0` solves `a*x = 0` for every
`a`. Check exceptional parameter values separately.

The same issue occurs with an independent symbolic right-hand side,
`a*x=b`. At `a=0`, the solution set is empty for `b != 0` and is the
whole domain for `b=0`. A symbolic rather than numeric right-hand side
is not a justification for dividing by `a`.

The conditions also state where the input is defined. For
`solve((a*x - 1)/y, x)` they are `Ne(y, 0)`, without which the equation has
no meaning, and `Ne(a, 0)`, without which it has no solution. The
coefficient of `(x + 1)/y` never vanishes where it is defined, so the only
condition of its root `-1` is `Ne(y, 0)`. For `solve(tan(a)*x - 1, x)` the
conditions exclude the zeros of `sin(a)` and the poles `cos(a) = 0`.
See [Check the claim](../user/correctness.md).

Neither function divides by a coefficient that is exactly zero:
`sqrt(2) + sqrt(3) - sqrt(5 + 2*sqrt(6))` vanishes by the principal
square-root identity, so multiplying it by `x` and setting it equal to
`1` has no solutions.

Audit 20 recovers the two-parameter `solveset` case as a union of a
singleton guarded by `a != 0` and the whole domain guarded by
`a == b == 0`. These are `ConditionSet` gates. Numeric substitution of a
free parameter in a gate independent of the bound variable must select
that gate; pinned `ConditionSet` otherwise ignores such a substitution
when its base set does not change. The unguarded pinned `solve(x*y + y, x)`
returns `[-1]`, although at `y=0` every `x` solves the equation.
