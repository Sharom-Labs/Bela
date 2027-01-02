# LambertW series about a nonzero argument uses the expansion at zero

In pinned SymPy 1.14.0, `LambertW._eval_nseries` always returns the power
series of `W(z)` about `z = 0`, substituting the series of the argument for
`z`, even when the argument does not tend to 0. About any other point the
result is not the expansion of `W(arg)`:

```python
from sympy import LambertW, O, Symbol, limit, series

x = Symbol('x')
assert series(LambertW(1 + x), x, 0, 1) == O(x)  # true: LambertW(1) + O(x)
series(LambertW(1 + x), x, 0, 3)  # not the Taylor series of W at 1
limit((LambertW(1 + x) - LambertW(1))/x, x, 0)  # -oo; true W(1)/(1 + W(1))
```

Independent argument: `W` is analytic at `z = 1` (the only finite
singularity of the principal branch is the branch point `-1/e`), with
`W'(z) = W/(z*(1 + W))`. So `W(1 + x) = W(1) + W(1)/(1 + W(1))*x + O(x**2)`,
with `W(1) = 0.5671432904...` (the omega constant, `W(1)*exp(W(1)) = 1`),
and the difference quotient tends to `W(1)/(1 + W(1)) = 0.3618962566...`.
mpmath's `taylor(lambertw, 1, 2)` gives the coefficients
`0.567143290409784, 0.361896256634889, -0.107270323141072`.
A constant term of zero cannot be right since `W(1) > 0`.

sympy-Bela uses the `z = 0` series only when the argument tends to 0 and otherwise
expands by Taylor through the derivative, declining at `-1/e` (T0451 F25).
