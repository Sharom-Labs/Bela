# `checkodesol` confirms solutions that hold only for positive symbols

In SymPy 1.14.0 the last test in `checkodesol` (`sympy/solvers/ode/subscheck.py`,
"posify the expression") replaces every free symbol of the residual numerator by
a positive dummy before simplifying. A residual that vanishes only when all
symbols are positive is then reported as zero, so `checkodesol` returns
`(True, 0)` for functions that are not solutions:

```python
from sympy import Abs, Eq, Function, Symbol, checkodesol, log, re, sign
x = Symbol("x")
a = Symbol("a")
f = Function("f")
checkodesol(x*f(x).diff(x) - a*f(x), Eq(f(x), x**re(a)))
checkodesol(f(x).diff(x) - Abs(x), Eq(f(x), x**2/2))
checkodesol(f(x).diff(x) - sign(x), Eq(f(x), x))
checkodesol(Abs(x)*f(x).diff(x) - 1, Eq(f(x), log(x)))
```

All four return `(True, 0)`. The true residuals are, respectively,
`(re(a) - a)*x**re(a) = -I*im(a)*x**re(a)` (at `a = 1 + 2*I`, `x = 3` it is
`-6*I`), `x - Abs(x)` (equal to `-3` at `x = -3/2`), `1 - sign(x)` and
`Abs(x)/x - 1` (both `2` at `x = -1`). None is zero for the unrestricted
symbols of the input. The same step confirms SymPy's own wrong `dsolve`
answers: `dsolve(x*f(x).diff(x) - a*f(x))` returns
`x**re(a)*(C1*sin(log(x)*Abs(im(a))) + C2*cos(log(x)*im(a)))`, two constants for
a first-order equation, and `checkodesol` reports `(True, 0)` for it.

SymPy's own test suite depends on this step in places where the solution is
wrong on part of the domain. `test_separable` checks `Eq(f(x), exp(C1*sin(x)))`
for `f' - f*log(f)/tan(x) = 0`. The residual is
`(C1*sin(x) - log(exp(C1*sin(x))))*exp(C1*sin(x))`, which is nonzero once
`im(C1*sin(x))` leaves `(-pi, pi]`: at `C1 = 4*I`, `x = 1` it is about
`0.897 - 3.933*I`. The implicit answers checked in
`test_slow_examples_1st_homogeneous_coeff_ode`
(`(x + sqrt(f**2 - x*f))*f' - f = 0`) and `test_slow_examples_1st_exact`
leave residuals such as `sqrt((f - x)*f) - f*sqrt((f - x)/f)`. These vanish for
`f > 0` (respectively `x > 0`) but not on the unrestricted domain.

sympy-Bela drops the positivity step. Only a residual that simplifies to zero
verifies a solution; otherwise `checkodesol` returns `(False, residual)`, the
existing convention for an unproved residual. Numeric sampling is not used to
answer `True`: agreement at sample points is not a proof of an identity
(Piecewise, Abs and sign residuals can vanish on the sampled region). Solutions
that are valid only for positive symbols are still verified when the symbols
are declared positive.

The same assumption picks a wrong primitive inside `dsolve`:
`dsolve(f(x).diff(x) - sqrt(x**3))` gives `C1 + 2*x**(5/2)/5`, whose slope is
`x**(3/2)`; at `x = -1` that is `-I`, while `sqrt(x**3)` is `I`. Bela returns
`C1 + 2*x*sqrt(x**3)/5`, which solves the equation for every `x`.

Adopted pinned data (`just/reference/sympy_adoptions.py`), each with the
original equation and expected solution unless stated:
- `separable_14`, `1st_homogeneous_coeff_best_04` and `1st_exact_07` carry
  SymPy's own `checkodesol_XFAIL` mark; `dsolve` still has to return the
  pinned solution.
- `fact_19` (`Derivative(f(x), x)**2 - x**3`) expects the two solutions with
  `2*x*sqrt(x**3)/5`.
