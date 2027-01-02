# Domains of Piecewise branches in binomial antiderivatives

These examples from the CAS integration benchmark compare the derivative
of each returned Piecewise branch with the integrand over its stated domain.
See the [compatibility ledger](../differences-from-sympy.md) for the corresponding
sympy-Bela behavior.

`meijerint_indefinite` expands its G-function through `hyperexpand`, whose
`HyperRep` classes return `Piecewise((big, Abs(z) > 1), (small, True))`.
The `big` form is the continuation of the function *along circles from the
negative real axis*, recorded for a polar argument; once the result is
unpolarified it is the principal-branch value on only one half of
`Abs(z) > 1`. The `small` form can likewise rest on a polar identity such as
`sqrt(x - 1) = I*sqrt(1 - x)`, true on one half-plane only. The result is an
antiderivative whose derivative is `-f` on the other half of the piece's own
condition. For example:

```python
>>> integrate(x/sqrt(2 - 3*x), x)
Piecewise((-2*I*x*sqrt(3*x - 2)/9 - 8*I*sqrt(3*x - 2)/27, Abs(x) > 2/3),
          (-2*x*sqrt(2 - 3*x)/9 - 8*sqrt(2 - 3*x)/27, True))
```

`sqrt(2 - 3*x) = I*sqrt(3*x - 2)` only when `Im(x) < 0` or `x > 2/3`. At
`x = -40/7 + 5*I/7` (inside `Abs(x) > 2/3`, away from every branch cut) the
first piece's derivative is `1.30903 - 0.0899629*I` while the integrand is
`-1.30903 + 0.0899629*I`: exactly `F' = -f`. On the real ray (`x = -29/11`)
it is `0.837507` against `-0.837507`. The `True` piece is an antiderivative
everywhere, and Bela returns it alone.

An exact witness is `x = -5/3`: multiplying the integrand and the
active branch's derivative by `sqrt(2 - 3*x)` gives `-5/3` and `5/3`
respectively. Mutating the slope from 3 to 4 gives the same sign error at
`x = -3/2` (scaled values `-3/2` and `3/2`). Both points lie strictly
inside the reported `Abs(x)` branch. The exact replay verifies the
Bela primitive on both inputs by multiplying its derivative by the
same square root and comparing the resulting polynomials.

Every case below was checked at the benchmark's witness and at a second
witness off the real and imaginary axes (30 digits; relative error
`|F' - f|/max(1, |F'|, |f|)`; the fixed result's derivative simplifies to
the integrand or agrees at 400 random real and complex points):

| Integrand | Wrong piece (SymPy 1.14) | Witnesses: error | Bela result |
|---|---|---|---|
| `x/sqrt(2 - 3*x)` | `Abs(x) > 2/3` | `-29/11`: 1.675; `-40/7 + 5*I/7`: 2 | `-2*x*sqrt(2 - 3*x)/9 - 8*sqrt(2 - 3*x)/27` |
| `x**2/sqrt(x - 1)` | `True` (uses `I*sqrt(1 - x)`) | `-3/11 - 6*I/13`: 0.494; `-3/7 - 5*I/7`: 1.098 | `2*x**2*sqrt(x - 1)/5 + 8*x*sqrt(x - 1)/15 + 16*sqrt(x - 1)/15` |
| `sqrt(x - 1)/(x + 1)` | `True` | `-17/11 - 16*I/13`: 2; `-20/7 - 5*I/7`: 1.991 | `2*sqrt(x - 1) + 2*sqrt(2)*asin(sqrt(2)/sqrt(x + 1))` |
| `1/(x**2*sqrt(16*x**2 - 9))` | `True` (uses `I*sqrt(9 - 16*x**2)`) | `-1/11 + 3*I/13`: 2; `1/3 - I/5`: 2 | `sqrt(16*x**2 - 9)/(9*x)` |
| `x**2*sqrt(9 - x**2)` | `Abs(x**2) > 9` | `27/11 + 24*I/13`: 2; `-40/7 - 31*I/7`: 1.993 | `-x**5/(4*sqrt(9 - x**2)) + 27*x**3/(8*sqrt(9 - x**2)) - 81*x/(8*sqrt(9 - x**2)) + 81*asin(x/3)/8` |
| `x**2*sqrt(5 - x**2)` | `Abs(x**2) > 5` | `-26/11`: 0.656; `-40/7 - 31*I/7`: 1.998 | `-x**5/(4*sqrt(5 - x**2)) + 15*x**3/(8*sqrt(5 - x**2)) - 25*x/(8*sqrt(5 - x**2)) + 25*asin(sqrt(5)*x/5)/8` |
| `sqrt(9 - x**2)/x` | `Abs(x**2) > 9` | `-34/11`: 0.970; `-40/7 - 31*I/7`: 1.894 | `sqrt(9 - x**2) + 3*log(x**2)/2 - 3*log(sqrt(1 - x**2/9) + 1)` |
| `sqrt(4 - 3*x**2)/x` | `Abs(x**2) > 4/3` | `-35/11`: 0.233; `-40/7 - 31*I/7`: 1.987 | `sqrt(4 - 3*x**2) + log(x**2) - 2*log(sqrt(1 - 3*x**2/4) + 1)` |
| `1/(x*sqrt(2*x - 25))` | `1/Abs(x) > 2/25` | `19/11 - 17*I/13`: 0.198; `-20/7 - 13*I/7`: 0.106 | `-2*asin(5*sqrt(2)/(2*sqrt(x)))/5` |
| `sqrt(x)*(x + 1)` (SymPy's `test_issue_4884`) | `True` (uses `I*sqrt(-x)`) | `-1/2 - I/3`: 0.932 | `2*sqrt(x)*(x + 1)**2/5 - 2*sqrt(x)*(x + 1)/15 - 4*sqrt(x)/15` |
| `x**4*sqrt(1 - x**2)` (Bela `test_hyperexpand_formulae`) | `Abs(x**2) > 1` | `-17/11`: 0.0155; `51/55 + 68*I/55`: 2.0; `-51/55 - 68*I/55`: 1.993 | the `True` piece (`... + asin(x)/16`) |
| `sqrt(sqrt(x) - 1)` (Bela `test_hyperexpand_formulae`) | `True` (uses `I*sqrt(1 - sqrt(x))`) | `9/55 - 12*I/55`: 1.526; `-9/55 - 12*I/55`: 1.895 | the `Abs(sqrt(x)) > 1` piece |
| `x**(1/3)*(x + 1)`, `x**(1/3)*(x + pi)`, `x**(2/3)*(x + pi)`, `(I*x - 1)**(1/3)` (`meijerint_indefinite`) | `True` (uses `(-x)**(1/3)*exp(I*pi/3)`) | `-1/2 - I/3`: 0.878; others up to `sqrt(3)` | the `Abs(...) > 1` piece |

The fix (`crates/bela-core/src/integrals/meijer/branch_check.rs`) checks a
two-piece Meijer-G antiderivative of a parameter-free integrand at 24 probe
points on both real rays and in all four quadrants. When one piece
differentiates back to the integrand at every probe and the other fails at
a probe inside its own condition, the wrong piece is dropped. Results whose
pieces are not demonstrably wrong are unchanged.

**With a parameter.** The same pattern appears with a symbolic parameter,
where integration by parts hands the algebraic part of an inverse secant
or cosecant to `meijerint_indefinite` (Rubi 5.6.1 #85, 5.6.2 #14):

| Integrand | Wrong piece (SymPy 1.14) | Witness: error | Bela result |
|---|---|---|---|
| `1/sqrt(1 - 1/(c**2*x**2))` | `I*x*sqrt(-1 + 1/(c**2*x**2))` under `1/Abs(c**2*x**2) > 1` | `c = 9/7, x = 9/55 - 12*I/55`: 0.69 | `x*sqrt(1 - 1/(c**2*x**2))` |
| `x*acsc(c*x)`, `x*asec(c*x)`, `x*(d + e*x**2)*acsc(c*x)` | the same piece inside the result | as above | `x**2*acsc(c*x)/2 + x*sqrt(1 - 1/(c**2*x**2))/(2*c)` (and likewise) |
| `sqrt(2/3 - x)/(x + 2*r - 1)` (`r` real; fuzz pass 10) | `2*I*sqrt(x - 2/3) - 2*I*atan(sqrt(x - 2/3)/sqrt(polar_lift(2*r - 1/3)))*sqrt(polar_lift(2*r - 1/3))`, a single expression: `F' = -f` at all 114 tested real points (`x = -3.77, r = 1.76`: 2) and 110 of 200 complex points | `2*sqrt(2/3 - x) - 2*(6*r - 1)*Piecewise((-atan(sqrt(2/3 - x)/sqrt(1/3 - 2*r))/(3*sqrt(1/3 - 2*r)), r < 1/6), (..., True))`, right at every tested point |
| `1/(x**2*sqrt(1 - x**2/a**2))`, `acsc(a/x)/x**3` | `-I*sqrt(-1 + x**2/a**2)/x` under `Abs(x**2/a**2) > 1` | `a = 9/7, x = 51/55 + 68*I/55`: 0.60 | `-sqrt(1 - x**2/a**2)/x`; `-acsc(a/x)/(2*x**2) - sqrt(1 - x**2/a**2)/(2*a*x)` |

The `True` piece is right everywhere, but the check never counted it as
valid: at the probes where a complex parameter direction times a complex
`x` direction is real (`(-3 + 4*I)*(3 + 4*I) = -25`), `1 - 1/(c**2*x**2)`
lies exactly on the negative real axis, the integrand's own branch cut,
and the unevaluated exact powers evaluate with rounding noise that puts the
integrand and the piece's derivative on opposite sides of the cut. The
check now tests whether the integrand jumps across such a probe (its values
at `x*(1 + I/10**7)` and `x*(1 - I/10**7)` differ relatively by more than
`1e-3`) and, if so, does not count a failure there against a piece's
validity. This applies to probes with parameters only; parameter-free
results keep their verdicts and repairs. Each Bela result above agrees
with the integrand at 200 complex points with real parameters of random
signs and 200 with complex parameters (largest relative error `3e-41`).
