# Nonlinear solve discards equations involving only parameters

In SymPy 1.14.0, `nonlinsolve([x], [k])` returns `{(EmptySet,)}`.
However, at `x=0` every `k` is valid and at `x=1` none is. The result
cannot represent both fibers without a condition on `x`.

The suite's `nonlinsolve([x, y-x-5], [y])` has exactly one solution,
`(5,)`, when `x=0`, and no solution otherwise. sympy-Bela returns a set
of tuples that retains both equations; specializing its free parameter
selects the correct fiber.

For an expression target, Bela returns the values the expression takes
on the solutions of the original system (its image), wrapped in solution
tuples. For `x**2 - 1 = 0`, the only roots over the complex numbers are
`-1` and `1`, since the equation factors as `(x-1)*(x+1) = 0`. The target
`sin(x)` therefore takes the values `{sin(1), -sin(1)}`, reported as
`{(-sin(1),), (sin(1),)}`. The target `x+y` similarly gives
`{(y-1,), (y+1,)}`.

Treating `sin(x)` as an independent unknown gives a different but still
nonempty answer. Mathematica's `Reduce` reads it that way: it returns
`x == -1 || x == 1` and leaves the target free. SymPy returns `EmptySet`, which matches
neither reading.

```python
from sympy import Symbol, nonlinsolve, sin

x = Symbol("x")
nonlinsolve([x**2 - 1], [sin(x)])
```

In `test_substitution_with_infeasible_solution`, `m2`, `m4`, `m5`, `m6`,
and `m7` are independent zero equations, not solve targets. Setting `m2=1`
makes the system inconsistent, as does setting any one of the other four
to `1`. On the all-zero specialization (including the targets and all
other parameters), every equation vanishes. Setting only the target `m0`
to `1` then violates the first equation.

Bela returns a `ConditionSet` over the ordered tuple of targets,
with the conjunction of the original equations as its membership
predicate. This representation is exact without claiming to have
parametrized the branches: a tuple is in the set if and only if every
original equation holds on it. The guarded test checks both the
independent and target-dependent equations after specialization.
Invalid noncommutative polynomial generators still raise the existing
`GeneratorsError`.
