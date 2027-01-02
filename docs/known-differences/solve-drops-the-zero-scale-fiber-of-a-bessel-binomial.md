# `solve` drops the zero-scale fiber of a Bessel binomial

SymPy 1.14.0 divides out the leading coefficient in this example:

```python
from sympy import Float, Rational, Symbol, besseli, solve

x, y = Symbol('x'), Symbol('y')
r = Symbol('r', real=True)
f = r**4*x**8 + besseli(Rational(9, 16), Float(1)/y)
roots = solve(f, x)
```

The eight formulas contain a negative power of `r`. They omit the
whole complex plane on the admissible fiber `r=0`, `y=-I/t`, where
`t` is a zero of `J_(9/16)` in `(1, 6)`. Directed Arb bounds give a
positive value at 1 and a negative value at 6, so such a zero exists.
For positive `t`, `I_nu(I*t) = exp(I*pi*nu/2)*J_nu(t)` on the principal
branch. Thus both terms vanish there, and `x=1` is one missing root.
The certificate uses a sign change, not a rounded approximation to a root.

The same witness construction works for order `25/16` in the historical
literal mutation (seed 883, record `:1468`). The original is seeded in
`tests/py/fuzz/document_seeds/solve-bessel-zero-scale.json`. With seed 894,
the document corpus mutator changes the order from `9/16` to `25/16`.
The three-way document replay refutes SymPy on both inputs.

Both sympy-Bela interfaces now decline the finite-list request for these
shapes. Regression: `tests/py/solvers/solvers/test_solve_bessel_zero_scale.py`.

The seed-883 document mutations also cover order `27/64` and argument
`Float(3)/y` (in separate inputs). For argument `c/y`, the same sign-change
certificate gives a missing root `x=1` on `r=0, y=-c*I/t`. Both mutations
produced divided lists on all three pre-fix interfaces. The extended Bela
guard matches the mutated order and argument scale before inversion;
the regression covers exact and floating representations of the scale.
