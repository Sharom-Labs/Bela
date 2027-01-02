# Definite fractional powers can use one branch across zero

Pinned SymPy 1.14.0 evaluates the integral of `(-x)**(1/3)*cos(x)` over
`[-1, 1]` to a purely imaginary value. The principal cube root is real
on the negative half of the integration variable and has phase `pi/3`
on the positive half. The integral is the positive real half-integral
of `x**(1/3)*cos(x)` times `1 + exp(I*pi/3)`, approximately
`0.9114 + 0.5262*I`.

sympy-Bela splits at zero when a noninteger power can change branches there,
checks each half separately, and leaves the integral unevaluated if a
half cannot be computed. For an odd real integrand such as
`(x**2)**(1/3)*sin(x)`, the two halves cancel.

```python
import sympy

x = sympy.Symbol('x')
sympy.integrate((-x)**sympy.Rational(1, 3)*sympy.cos(x), (x, -1, 1))
```
