# Gauss–Jacobi loses the distance to an endpoint

Pinned reproducer for SymPy 1.14.0:

```python
from sympy import Rational
from sympy.integrals.quadrature import gauss_jacobi

alpha, beta = -1 + Rational(1, 10**40), Rational(1, 2)
x, w = gauss_jacobi(2, alpha, beta, 20)
assert str(x[-1]) == '1.0000000000000000000'
x, w = gauss_jacobi(4, alpha, beta, 20)
assert str(w[-1]) == '3.4605659136987035430e+39'
```

Both exponents exceed −1. This is a positive measure on the open interval:
Gauss nodes are strictly interior. Rounding the very close node to 1
is not harmless. In moments of `(1-x)/2` the term from that node is
omitted altogether, even though its weight grows as the reciprocal
of `alpha+1`. Interchanging the exponents reflects the problem to −1.

At order four, absolute root refinement also corrupts the weight of
that node. The exact mass is `2**(alpha+beta+1)*beta_function(beta+1,
alpha+1)`, approximately `1.4142135623730950488e+40`. The reported
weights sum to only about 24.47% of that mass.

Native sympy-Bela, C and `sympy-correct` use locally refined root intervals and
preserve the endpoint distance when both exponents are exact rationals
above −1 and either is within 1/10 of −1. `sympy-strict` keeps its existing
producer. The pinned oracle inputs (seed `230241`) are replayed by
`just hunt-replay --family jacobi` and checked against independent beta
moments rather than comparison with another quadrature implementation.
Both witness calls are also recorded as [mutable fuzz seeds](../../tests/py/fuzz/document_seeds/gauss-jacobi-loses-endpoint-distance.json).
