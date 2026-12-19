# Affine solvers lose the zero-coefficient fiber

In SymPy 1.14.0, with unrestricted `a, x = symbols('a x')`,
`solveset(a*x - 1, x)` and `solve(a*x - 1, x)` return `{1/a}` and
`[1/a]`, respectively. Substituting `a=0` produces `zoo`, not the
empty solution set: the original equation specializes to `-1=0`.
Likewise, the returned `{0}` for `solveset(a*x, x)` is incomplete
at `a=0`, where every finite complex number solves the equation.
The off-zero formulas follow directly by division and are valid for
nonreal as well as real nonzero coefficients.

bela preserves the original affine predicate in a `ConditionSet` when
it cannot unconditionally divide by this coefficient. List-valued
`solve` guards its root with a one-arm `Piecewise` in both Python
profiles and through the shared native and C operation. This applies to
compound coefficients as well as symbols, and to a single equation
passed in a list. A guard is needed when the coefficient can vanish on
its defined domain and the right-hand side is not identically zero.
Scoped assumptions can establish nonvanishing, as can expressions such
as reciprocals and exponentials. A zero right-hand side already admits
`x = 0` wherever the equation is defined. Internal linear solves do not
use the public `solve` carrier. Use `solveset` for its set-based result,
and check exceptional parameter values separately.

The same issue occurs with an independent symbolic right-hand side,
`a*x=b`. At `a=0`, the solution set is empty for `b != 0` and is the
whole domain for `b=0`. A symbolic rather than numeric right-hand side
is not a justification for dividing by `a`.

An answer guard does not restate the input domain. In
`solve((a*x - 1)/y, x)`, the returned root `1/a` is guarded by `a != 0`,
not by `y != 0`. The latter is a definedness premise: the equation is
not defined at `y = 0`. The coefficient of `(x + 1)/y` never vanishes
where defined, so public `solve` returns `[-1]` without a Piecewise.
To see that premise, use `solve((x + 1)/y, x, bela={"conditions": True})`.
Its `.result` is `[-1]` and its `.conditions` is `[Ne(y, 0)]`. This
premise [records where the input is defined](../user/correctness.md),
independently of whether the reported root is admissible.

For `solve(tan(a)*x - 1, x)`, the answer guard excludes the zeros of
`sin(a)`, while the opt-in conditions exclude the poles `cos(a) = 0`.
An exactly zero slope is never divided out: `sqrt(2) + sqrt(3) -
sqrt(5 + 2*sqrt(6))` vanishes by the principal square-root identity, so
multiplying it by `x` and setting it equal to `1` has no solutions.

Audit 20 recovers the two-parameter `solveset` case as a union of a
singleton guarded by `a != 0` and the whole domain guarded by
`a == b == 0`. These are `ConditionSet` gates. Numeric substitution of a
free parameter in a gate independent of the bound variable must select
that gate; pinned `ConditionSet` otherwise ignores such a substitution
when its base set does not change. The unguarded pinned `solve(x*y + y, x)`
returns `[-1]`, although at `y=0` every `x` solves the equation.
