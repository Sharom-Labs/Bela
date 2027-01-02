# Limits and series of Abs use a rule for real arguments

SymPy 1.14.0 expands `Abs(z)` as `z*sign(z)`, which holds for a real `z`.

- `limit(Abs(x + c), x, 0)` is `c*sign(c)`, which at `c = I` is -1. The value is 1.
- `limit((Abs(1 + I*x) - 1)/x**2, x, 0)` is `oo*I`. The value is 1/2.
- `limit((Abs(x + y) - Abs(x - y))/(2*x), x, 0)` is `sign(y)`. For a complex `y`
  it is `re(y)/Abs(y)`.
- `Abs(x - a).nseries(x, 1)` has `sign(1 - a)*(x - a)`, also for a complex `a`.

sympy-Bela uses `sqrt(z*conjugate(z))` unless the argument is known to be real.
