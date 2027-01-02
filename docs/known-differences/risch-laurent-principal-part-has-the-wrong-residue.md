# Laurent principal parts at nonunit derivation speeds

For this constant nonunit derivation speed, the principal fraction returned
by SymPy 1.14.0 has a different residue from the Laurent expansion:

```python
from sympy import Poly, symbols
from sympy.integrals.risch import DifferentialExtension, laurent_series

x, t = symbols('x t')
s = 18446744073709551617
f = t**2 - 1
tower = DifferentialExtension(extension={'D': [Poly(1, x), Poly(s, t)]})
p, q, jets = laurent_series(Poly(36, t), Poly((t-2)*f**2, t), Poly(f, t), 2, tower)
assert p.eval(0) / q.eval(0) == (4*s - 12) / Poly(s*s, t).as_expr()
```

In unit-speed coordinates the double-pole coefficients are `-3` at
`t=-1` and `-9` at `t=1`; the residues are `-4` and `0`. With derivation
speed `s`, the two orders scale by `1/s**2` and `1/s`, respectively.
Thus the expected principal fraction at `t=0` is `(-4*s-12)/s**2`.
The reference differs by exactly `8/s`. Both sympy-Bela interfaces passed
exact checks of the returned fraction and of both jet polynomials in
the seed-883 historical replay.

Three-backend replay seed: `tests/py/fuzz/document_seeds/risch-laurent-principal-part.json`.
