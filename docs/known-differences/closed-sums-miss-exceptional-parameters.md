# Closed sums miss the parameter values that make them undefined

Gosper's method finds an antidifference with a denominator that can depend on a
parameter. SymPy 1.14.0 ignores the values where it vanishes, so for a
nonnegative integer `n`, `summation((-1)**i*binomial(n, i), (i, 0, n))` is `0`.
The sum is `1` at `n = 0`.

Some hypergeometric sums come out undefined for every parameter:

```python
summation((2*i**2 + x*i**3)/(2*i*(i + S(1)/2)), (i, 1, n))
```

is a `Piecewise` whose first value contains `zoo`, `oo` and `exp_polar(0)`. For
`x = 0` and `n = 1` the sum is `2/3`.

The sum of `1/((c*n + 2)*(c*n + 7))` over `n >= 0` is a `Piecewise` with the value
`zoo*gamma(1 + 2/c)/gamma(2/c) - zoo*gamma(1 + 7/c)/gamma(7/c)` in its first
pieces.

sympy-Bela finds the sum again at each exceptional value and returns a `Piecewise`
when it can represent the cases. It leaves a sum unevaluated if its value
would be undefined.

If specializing a held rational tail makes it telescope, `simplify()` can
recover the exact value. For `c = 5` the summand is
`(1/(5*n + 2) - 1/(5*n + 7))/5`, so the tail is `1/10`. The same
simplification leaves a tail held if a denominator vanishes at an included
lattice point.

The closed form of a power series can have a gap where the series converges:
`Sum(x**k/(k + 1), (k, 0, oo)).doit()` is `-log(1 - x)/x`, which is `nan` at
`x = 0`, where the sum is `1`. SymPy gives the closed form for `Abs(x) <= 1` and
`x != 1`. Bela leaves out `x = 0`, too, and the sum stays there. If the gap goes
away when the form is simplified, Bela gives the simpler form: `atan(x)` instead of
`x*(atan(x)/x)`.

The odd series `sum(x**(2*i+1)/(2*i+1), i >= 0)` and its alternating
variant have the closed forms `atanh(x)` and `atan(x)`, respectively. Both
series are zero at `x = 0`. On the unit circle, the sequence of partial sums
of `(x**2)**i` (respectively `(-x**2)**i`) is bounded except when the ratio
is 1; Dirichlet's test then gives convergence. At ratio 1 the remaining
factor is a nonzero constant times the odd harmonic series. The guard keeps
these divergent points out without discarding convergent parts of the circle.
