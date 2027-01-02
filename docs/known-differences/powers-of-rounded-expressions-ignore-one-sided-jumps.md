# Powers of rounded expressions can ignore one-sided jumps

Pinned SymPy 1.14.0 gives `4` for the left limit of `2**floor(x)` at `2`.
The floor is `1` throughout `1 < x < 2`, so the left limit is `2`. For the
left limit of `frac(x)**x` at `1`, it gives `exp(-1)` instead of `1`:
`frac(x)` equals `x` throughout `0 < x < 1`.

sympy-Bela selects the rounded expression on the requested side before
computing the limit of the power. It retains the varying part of the
fractional part, so that, for example, `frac(x)**(1/x)` tends to `E` from
below at zero: there it is `(1+x)**(1/x)`.

```python
import sympy

x = sympy.Symbol('x')
sympy.limit(2**sympy.floor(x), x, 2, dir='-')
sympy.limit(sympy.frac(x)**x, x, 1, dir='-')
```

The rounded argument need not be a rational function: from the left,
`2**floor(sqrt(x))` tends to `2` at `4`, `2**floor(tan(x))` to `1` at `pi/4`,
and `2**floor((x**2 - 1)/(x - 1))` to `2` at `1`, and SymPy gives the value at
the point (or on the other side) for each. Bela finds the limit of the argument
and, where that is an integer, the sign of the difference from its leading
term. `Mod`, `Heaviside`, and the conditions of a `Piecewise` inside another
function are decided in the same way. Where the sign can't be found, the limit
stays unevaluated.

```python
sympy.limit(2**sympy.floor(sympy.sqrt(x)), x, 4, dir='-')
sympy.limit(3**sympy.Mod(x, 2), x, 2, dir='-')
```

`acot(u)` jumps where a real `u` passes zero, and `atan(u)` where it passes
infinity. SymPy finds `-pi/2` for `acot(x)` left of `0`, but `exp(pi/2)` for
`exp(acot(x))`, whose limit is `exp(-pi/2)`. So the integral of the positive
`exp(atan(1/x))/(x**2 + 1)` from `-oo` to `0` came out as `1 - exp(pi/2)`, and is
`1 - exp(-pi/2)`. Bela writes `sign(u)*pi/2 - atan(u)` for `acot(u)` there.

```python
sympy.limit(sympy.exp(sympy.acot(x)), x, 0, dir='-')
sympy.integrate(sympy.exp(sympy.atan(1/x))/(x**2 + 1), (x, -sympy.oo, 0))
```
