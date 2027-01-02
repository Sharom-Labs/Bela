# Definite integrals use primitive conditions at parametric endpoints

SymPy 1.14.0 (and earlier sympy-Bela) substitutes endpoints into a conditional
primitive without replacing its conditions by conditions for the integral.
With unrestricted `a, x = symbols('a x')`:

- `integrate(x**a, (x,0,1)).subs(a,-2)` is `zoo`, even though the
  integral of the positive `x**(-2)` diverges to `+oo`. With `a=I` the
  same symbolic result raises on a real comparison, but the integral
  converges to `1/(1+I)`. The endpoint term tends to zero exactly when
  `re(a+1)>0`; outside this region positive real integrands diverge to
  `+oo`, and the nonreal divergent fibers remain unevaluated.
- `integrate(exp(a*x), (x,0,1)).subs(a,I)` raises on a real comparison.
  The finite-interval integral exists for every finite complex `a`: it
  is `(exp(a)-1)/a` for `a != 0` and `1` at `a=0`.
- `integrate(exp(-(a+1)*x), (x,0,oo)).subs(a,1+I)` leaves an integral
  although `re(a+1)>0` and the value is `1/(2+I)`. The shifted angular
  condition in the reference misses one side of the decay sector. At
  zero rate the angular test can raise (`arg(0)` is undefined). The
  exact condition is `re(a+1)>0`, derived by evaluating the exponential
  primitive at a real cutoff and taking that cutoff to infinity.

The audit covers both unshifted and rationally shifted parameters. The
upstream-suite witnesses are in `just/reference/sympy_adoptions.py`.

### Scaled and finite-bound variants (audit 19)

Multiplying the Laplace integrand by 4 can send it back through the
incorrect angular test: the rate-zero specialization must be `oo`.
For endpoint `H > 0`, the convergent power integral is
`H**(a+1)/(a+1)` when `re(a)>-1`; real `a<=-1` diverges to `oo`.
Finite-interval exponential and cosine integrals instead have removable
rate-zero singularities (the value is `H` times the prefactor).
Their nonzero-rate formulas are valid at *complex* rates as well, so an
ordered comparison on the rate cannot guard them.

The primitive difference for `b/(1+a*x)**2` can miss an interior pole:
`a=-1`, `b=1`, `H=2` gives a divergent positive integral, although its
endpoint primitive difference is finite. At `a=0` the answer is `b*H`,
not a primitive pole. Bela leaves the original integral pending if the
pole can move into the interval. It also preserves `b*x**a*log(x)` as a
whole: moving `b` outside a held integral does not preserve the zero
fiber reliably when the improper integral diverges before scaling.

Audit 20 resolves the held rational and logarithmic integrals on each
certifiable region. For the rational integrand, the pole is on `[0,H]`
exactly when `a` is real and `a <= -1/H`; off that region the value is
`b*H/(1+a*H)`. The logarithmic moment exists if `re(a)>-1` and is
`b*H**(a+1)*(log(H)-1/(a+1))/(a+1)`. Real divergent fibers use signed
infinities, a zero prefactor gives zero, and other divergent fibers keep
the original integral. The adoption witness checks endpoint and interior
poles, the removable zero-rate fiber, and the logarithmic boundary.

### Poles that a parameter can move onto the path

`integrate(1/(x + y)**2, (x, 0, 1))` is `-1/(y + 1) + 1/y` in SymPy 1.14.0.
At `y = -1/2` that is `-4`, but the integrand is positive and the integral
diverges at `x = 1/2`. Likewise
`integrate(1/(pi*(1 + (x - a)**2)), (x, -oo, oo))` has its poles
`x = a +- I` on the real line when `im(a) = +-1`. Bela returns the value on
the region where no pole lies on the path, and the integral otherwise.
Adopted: `integrals/tests/test_integrals.py::test_issue_14096` (first
assertion) and `::test_issue_21721`.
