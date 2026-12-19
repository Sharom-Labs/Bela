# Generalized Gauss–Laguerre can return a negative weight

Pinned reproducer (SymPy 1.14.0, Python ground types, fresh process):

```python
from sympy import Rational
from sympy.integrals.quadrature import gauss_gen_laguerre

x, w = gauss_gen_laguerre(4, -1 + Rational(1, 10**40), 20)
assert str(x[0]) == '4.5917748078995605780e-41'
assert str(w[0]) == '-6.6219474657776625895e+39'
```

The integration measure is positive, so every weight must be positive:
apply quadrature to the square of the corresponding Lagrange basis
polynomial, which has degree at most twice the order minus two. Also,
the zeroth moment is Gamma(10^-40), positive and approximately 10^40.
The incorrect rule does not even integrate the constant polynomial.
Absolute root refinement loses relative accuracy on the tiny first node;
the original weight formula amplifies this by evaluating a second
polynomial near its own small root.

The native and `sympy-correct` paths use relative isolation and the
root-derivative weight formula for exact rational alpha above -1 when
`alpha+1` is less than `10**(-n_digits)`. The `sympy-strict` path retains
the upstream result, including its representation and exceptions.
See `tests/py/integrals/quadrature/test_quadrature_certificates.py` for the pinned output and
independent moment checks. The [mutable fuzz seed](../../tests/py/fuzz/document_seeds/gauss-gen-laguerre-loses-the-small-node.json) encodes the same call.
