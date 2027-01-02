# Solveset drops the zero fiber of a logarithmic coefficient

Verified on SymPy 1.14.0:

```python
from sympy import log, solveset, symbols
x, a, b = symbols('x a b')
solveset(a*log(b)*x**2 + x - 1, x)  # two roots divided by 2*a*log(b)
```

At `b=1`, the coefficient of `x**2` vanishes and the original
equation is `x - 1 = 0`; its solution is `{1}`. Neither expression in
the unconditional quadratic formula is valid there. sympy-Bela guards the
quadratic formula and solves the equation again where a denominator
factor, including `log(b)`, vanishes.

Regression: `tests/py/solvers/solveset/test_solveset_parameter_fibers.py::test_nonpolynomial_divisor_gets_its_own_zero_fiber`.

## The generic quadratic in the introductory notebooks

For unrestricted `a, b, c, x = symbols('a b c x')`, SymPy 1.14.0
returns only the two quadratic-formula roots from
`solveset(a*x**2 + b*x + c, x)`, without requiring `a != 0`.
For example, at `a=0, b=2, c=-6` the equation has the single root `3`,
but the returned formulas divide by zero. Bela returns the full split:

| Parameters | Solution set over the complex numbers |
| --- | --- |
| `a != 0` | Quadratic-formula roots |
| `a = 0, b != 0` | `{-c/b}` |
| `a = b = c = 0` | `Complexes` |
| `a = b = 0, c != 0` | `EmptySet` |

This is why the two quadratic examples in the Jupyter and marimo
introductions differ, both when written as an expression and as an `Eq`.

## Other vanishing factors

The same check applies to a denominator `log(u)-log(v)` in `2*u**x =
4*v**x`: for equal positive bases the equation has no solution, rather
than an unguarded quotient. For the affine equation with slope `tan(t)`
and constant term `sqrt(r)*Abs(tan(t))/sqrt(tan(t)**2+1)`, both terms
vanish at `t=0` and all real `x` solve the equation. For
`y - b*exp(a/x)`, the fiber `a=1, b=y=0` also gives all real points
**except** the original pole `x=0`. The same domain applies on the
fiber `a=0, b=y=1`: for every nonzero real `x`, `exp(0/x)=1`.
Specializing the coefficient must not erase the original pole. On the
regular fiber `a=b=1, y=E`, the exponential equation reduces to
`1/x=1`, giving the single root `1`. For `a=1, b=0, y=1`, the left
side is `1` everywhere it is defined, so the set is empty.

## A base of one has a constant power (T0693)

For a positive base `b`, `b**y = 1` has every real solution at `b=1`;
otherwise it has only `y=0`, since `exp(y*log(b))` is injective in `y`
when the real multiplier `log(b)` is nonzero. The same argument for
`b**y = b**c` gives `{c}` on the regular fiber. SymPy 1.14.0 expects
`{0}` for `solveset(b**y - 1, y, S.Reals)` with positive symbolic `b`,
which misses, for example, the solution `y=2` at `b=1`.

For `(u/v)**w = 2` with positive `u, v`, the equal-base fiber is empty
(`1 != 2`); only the logarithm quotient with `u != v` remains. For
`a**x = b**x`, equal nonzero finite bases give the entire domain.
Distinct nonzero finite bases give the periods of
`exp(x*(log(a)-log(b))) = 1`, intersected with the requested domain;
the difference of principal logarithms need not be `log(a/b)`.

Regression: `tests/py/solvers/solveset/test_solveset_zero_fibers.py` checks
exact substitution and membership on the regular and constant fibers,
including zero and negative bases where allowed.
