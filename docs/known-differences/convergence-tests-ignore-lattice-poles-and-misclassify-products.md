# Convergence tests can ignore a pole or zero on the index lattice

Pinned SymPy 1.14.0, with integer `k`:

| Call | Reference | Certified answer |
|---|---|---|
| `Sum(1/(k**2-1), (k,-oo,oo)).is_convergent()` | `True` | `False` |
| `Sum(1/(k-5)**4, (k,4,oo)).is_absolutely_convergent()` | `True` | `False` |
| `Product(1-1/k**2, (k,1,oo)).is_convergent()` | `True` | `False` |
| `Product(4*k**2/(4*k**2-1), (k,6,oo)).is_convergent()` | `False` | `True` |
| `Product(cos(pi/k), (k,1,oo)).is_convergent()` | `True` | `False` |

The first two series contain poles. Eventual power decay cannot repair
undefined terms at included indices. Starting after a pole is different.
The third product has a zero factor at the first index: every partial
product is zero, not a finite **nonzero** limit as required by the method's
documentation. Starting at 2 gives the limit 1/2 by telescoping.
The last product is a Wallis tail: its factors are positive and their logs
are between 0 and `1/(4*k**2-1)`, a summable majorant. Hence it converges to
a finite positive product, independently of how symbolic log limits behave.

sympy-Bela now checks bounded rational polynomial zeros on infinite integer
ranges before running a tail test, and recognizes positive rational products
with summable `O(k**-2)` deviations. These proofs are not applied to arbitrary
symbolic or floating coefficients.

The cosine product has a zero factor at `k = 2`. Its tail from `k = 3`
is a different case: every factor is positive, and the deviations from 1
are summable because `1 - cos(t) <= t**2/2`. For an angle of the form
`c*pi/(k-m)`, with rational `c` and integer `m`, Bela can check for an
included pole or zero before using a tail test. To the right of `m`, the
last possible integer zero occurs at `m + 2*Abs(c)`, exactly when `2*c`
is an integer; the angle there is `pi/2` or `-pi/2`.
