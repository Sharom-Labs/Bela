# Mellin transforms are inverted term by term on different lines

SymPy 1.14.0 gives `integrate(1/((x**2 + 3)*(x**2 + 2)), (x, 1, oo),
meijerg=True)` as `1.0709`. The integrand is positive and below `1/x**4`, and
the value is `0.0709`.

The Meijer G algorithm finds a G-function for the integrand from its Mellin
transform, a sum of two terms on the strip `0 < re(s) < 2`:

```text
gamma(s)*gamma(1 - s)*(3/2)**s    and    gamma(2 - s)*gamma(s - 1)
```

Each term has a pole at `s = 1`, and the poles cancel in the sum. The inverse
is an integral along one line in the strip, the same for both terms. The
G-function of the first term belongs to a line left of `1`, that of the second to
one right of it, so the residue between them is lost. The same happens in
`inverse_mellin_transform`.

sympy-Bela takes a part of the strip where no term has a pole. Where only some poles
of a gamma function are left of it, Bela shifts the function, here
`gamma(s - 1) = gamma(s)/(s - 1)`, so that every pole is on its own side.

```python
import sympy

x, s = sympy.symbols('x s')
sympy.integrate(1/((x**2 + 3)*(x**2 + 2)), (x, 1, sympy.oo), meijerg=True).evalf()
transform = sympy.gamma(s)*sympy.gamma(1 - s)*3**s + sympy.gamma(2 - s)*sympy.gamma(s - 1)*2**s
sympy.inverse_mellin_transform(transform, s, x, (0, 2))
```
