# Real-axis branch selection for indefinite binomial powers

Pinned SymPy 1.14.0 returns primitives whose derivatives at `x=2` differ
from the integrand in all three cases:
`(x**2-1)**(3/4)`, `(x**2-1)**(1/3)` and `(x**3-1)**(1/3)`. The two
quadratic results also fail at `x=-2`. The earlier [complex counterexample](hypergeometric-binomial-primitive-uses-wrong-sheet.md)
is away from the cut, so this is not just a numerical convention at an exact
branch-cut point. `just/reference/sympy_adoptions.py` records the seven pinned
literals and witnesses for the binomial and [logarithm](risch-log-dependence-loses-principal-branch.md)
corrections. No shipped SymPy test or guard is supplanted by these witnesses.

For `z=x**n`, `b=1/n` and the positive rational exponent `p`, use two
charts with arguments `z` and `1-z`: use the former when `Re(z)<1/2`.
Both charts avoid the hypergeometric cut `[1,+infty)`. With
`q=exp(I*pi*p)`, the two real formulas are:

```
A = x*q*hyper((-p,b),(1+b,),z)
B = x/z**b * (q*C + (z-1)**(p+1)*hyper((1-b,1+p),(2+p,),1-z)/(n*(1+p)))
C = gamma(1+b)*gamma(1+p)/gamma(1+b+p)
```

Termwise differentiation of `x*hyper((-p,b),(1+b,),x**n)` cancels
`(b)_k/(1+b)_k = b/(b+k)` against `n*k+1`, giving `(1-z)**p`.
Multiplication by `q` gives the principal value where `z<1`. For the
second chart, `x/z**b` is locally constant (it is `-1` for negative real
`x` with `n=2`). The derivative in `z` of the second term in parentheses
is `z**(b-1)*(z-1)**p/n`, by the same series-coefficient cancellation around
`z=1`. The chain rule gives the original integrand. Gauss's value at `z=1`
is `C`, so the two primitives agree on the real chart overlap; they do not
introduce jumps at chart boundaries. The real derivative at a root is zero
by continuity (the nonconstant root term is of order `p+1`).

For generic complex `x` with `Im(z)<0` the first chart instead uses
`exp(-I*pi*p)` and adds `(q-exp(-I*pi*p))*C*x/z**b` to match the same
root chart. The complex derivative is understood off the genuine cuts.
The adoption is narrow: it applies to the three listed indefinite powers,
not arbitrary binomial moments. Strict Python calls retain the pinned
primitive; the correct profile, native Rust/C, and verified producer use the
charts. The general checker does not claim an exact proof for those charts.

To reproduce the isolated audit, run
`python -m just.reference.integral_branch_witnesses --produce` with the built
sympy-Bela and save stdout as JSON. Pass that JSON on stdin to
`python -m just.reference.integral_branch_witnesses` in a separate environment
with SymPy 1.14.0 and python-flint, without Bela. The audit differentiates the
actual output, checks the real charts and the off-cut witnesses with Arb,
and confirms that a scaled derivative is rejected. It also checks that the
pinned primitive still fails at each recorded witness.
