# QR returns three orthonormal columns in two dimensions

The same rank obstruction as #29040/#30780 appears after a full basis,
not just with one-row support. In 1.14, the original legacy input
`1794731121:197`, `Matrix([[x/z,3/4,q],[5,0,exp(100)]])` with rational q,
returns Q of shape (2,3) and R of shape (3,3). The smaller separately
constructed control `Matrix([[x,1,2],[1,0,3]])` has the same defect.
No three vectors in two scalar dimensions can be orthonormal: for an
arbitrary formal (2,3) matrix Q and arbitrary (3,2) dual H,
det(H*Q)=0 identically, whereas det(I3)=1. This also covers H=Q.H.
These are wrong decompositions, not harmless alternative representations.

The original first two columns have constant determinant -15/4 wherever
x/z is defined. For M=[[w,a,c],[b,0,d]], with a,b positive and finite,
put N=abs(w)^2+b^2>0. The independently derived complete factors are
Q=[[w,b],[b,-conjugate(w)]]/sqrt(N), and
R=[[sqrt(N),a*conjugate(w)/sqrt(N),(conjugate(w)*c+b*d)/sqrt(N)],
[0,a*b/sqrt(N),(b*c-w*d)/sqrt(N)]]. Exact rational identities prove both
Q.H*Q=I2 and Q*R=M. The tests also prove every actual native factor entry
equals this formula, using exact squared-modulus identities on the defined
complex domain (z!=0), not numerical agreement or invented real assumptions
on x/z. Here (a,b,c,d)=(3/4,5,q,exp(100)); the control uses (1,1,2,3).

Native previously timed out expanding the identically zero third residual.
Its first-two-column subproblem alone completed in 1.3 seconds. The engine
now uses its existing exact minor certificates to recognize a full basis
and computes the remaining finite scalar column's projection coefficients
without expanding its zero residual. Accumulation bounds, host-backed,
noncommutative entries and arbitrary unknown functions do not enter that field
proof. A bounded closed scalar grammar can also certify a remaining column's
generic defined domain, after every entry has a finite value at the same
assumption-valid point. Zero-base powers with unknown exponents are excluded:
a finite sample of `0**r` cannot prove generic finiteness. Incomplete bases
retain their original algorithm.

The initial `QR_FULL_SPAN_CORRECTIONS` pins two complete literal old/new factor
pairs in `tests/py/matrices/data/qr_full_span.json`. Raw-reference drift
fails closed and unlisted keys remain unchanged. The original baseline,
all factor expressions, and actual shrinker history are retained: 20
attempts did not preserve the timeout in a cheaper descriptor (16→16),
so the smaller hand control is explicitly not called that actual shrink.
Six fresh whole outcomes at hash seeds 0/1/42 are stable; original Native
now completes below 0.3 seconds in these observations. That initial batch did
not credit the other 13 QR inputs from timeouts, skipped execution or sample
agreement.
No production differential-oracle normalization is added.

## Further real-prefix cases

Two further original inputs have the same impossible reference shape:

- `1794873269:140`: `[[5,5,2],[EulerGamma**(-2),0,x]]`.
  The actual 40-attempt shrink (cost 17→15) gives
  `[[1,1,2],[EulerGamma**(-2),0,x]]`.
- `1794884974:286`: `[[3,o,z**3],[2*r,pi,0]]`, with real r and odd o.
  The actual 40-attempt shrink (cost 17→15) gives
  `[[1,1,z**3],[2*r,pi,0]]` with the SAME real-r assumption.

For a real first-two-column prefix of `M=[[a,b,c],[d,e,f]]`, put
`N=a**2+d**2`, `D=a*e-b*d`, and `P=D**2/N`. Here a is a positive
constant, so N>0; on D!=0, P>0. Let t=sqrt(N), u=sqrt(P), both positive.
The independently derived factors are
`Q=[[a/t,-d*D/(N*u)],[d/t,a*D/(N*u)]]`, and
`R=[[t,(a*b+d*e)/t,(a*c+d*f)/t],[0,u,D*(-d*c+a*f)/(N*u)]]`.
Exact polynomial reduction modulo `t**2-N` and `u**2-P` proves
`Q.H*Q=I2` and `Q*R=M`, including arbitrary complex c,f. The regression
normalizes each radical in EVERY complete native factor entry only after
proving its radicand equals N or P, then proves equality to that formula
by the same exact quotient-ring reduction. This is not a shape-only waiver,
a numeric sample comparison, or a choice of an unjustified square-root sign.

The engine extends its existing rational minor certificate to closed products
of exact nonzero constants and their integer powers, only for Laurent
polynomial inputs. It never certifies an arbitrary sum or a branch-sensitive
rank from this extension. EulerGamma is positive (for example,
EulerGamma >= 1-log(2)>0). In the pi case an assumption-valid r=0 point
has prefix determinant 3*pi (pi for the minimum); this proves nonidentity,
NOT nonvanishing at every specialization. D=0 is excluded from these generic
QR formulas. The bounded remaining-column proof admits x and z**3 without
pretending the corresponding symbols have globally finite assumptions.

Four additional complete literal reference/native pairs are stored in
`qr_defined_span.json` and registered under distinct reviewed keys. The old
pairs are unchanged; reference drift fails closed and unreviewed keys remain
untouched. No further QR inputs are credited from timeouts or shapes alone.

## Closed roots with dyadic coefficients

Legacy `1794691600:158` has input
`[[sqrt(3/4), z-2.5, sqrt(E)], [-1,5,1]]`. Both implementations could
return the impossible (2,3)/(3,3) shapes after floating residual arithmetic;
Native could also exceed the five-second replay budget. An actual 60-try
shared-rank-obstruction shrink reduces descriptor cost 16 to 11:
`[[2,-2.5,sqrt(E)],[-1,5,1]]`. The original prefix determinant is
`z + 5*sqrt(3)/2 - 5/2`, a polynomial with leading coefficient one; the
minimum determinant is exactly 15/2. Both have a full basis on their defined
generic domains, so the last column's orthogonal residual is zero.

Small Float literals are converted to exact dyadics only inside the bounded
rank certificate, with exponent/mantissa growth charged to its existing
budget. Huge exponents still use fixed nonzero atoms. Positive closed roots
are constants, unlike variable-base branch-sensitive roots. A finite scalar
column with a literal exact nonzero coordinate cannot vanish, and valid
imaginary sample coordinates can separate an exact imaginary determinant
component. No rounded determinant or post-hoc output truncation is used.

Two further complete literal pairs in `qr_closed_dyadics.json` match an
inspected scoped Source algorithm that computes projections onto the proven
full basis and sets its remaining residual to zero *before* normalization.
The source guard independently certifies the exact input prefix, finite
remaining column and polynomial leading coefficient, and checks the complete
matrix input; authentic hits and restoration are tested. For complex b, the
preceding formula uses `P=D*conjugate(D)/N` and replaces D by conjugate(D)
in R's last coefficient. Exact quotient-ring identities prove the ideal
field formula, including complex b, c and f.

Twenty 384-bit Arb points for the original (real/complex z), plus the closed
minimum, certify a raw Source Gram error greater than 0.1. Native's complete
factors match the corrected Source algorithm and their observed Gram and
reconstruction errors are bounded by 1e-8 on these points. This is **not** an
exact identity certificate for rounded Float output or a uniform precision
guarantee: an initial 1e-11 bound fails at an ill-conditioned real point,
where reconstruction error is about 1.3e-10; that failed observation is
retained. The dimensional defect, not ordinary Float rounding, is the bug
being corrected. No new self-check finding or extra legacy input is invented.

Hunt 4 independently refuted the pinned reference on the legacy shape
`Matrix([[1,-1,0],[3,2*k,1]])` with integer `k`: its three columns in
`Q` exceed the two-dimensional row support. The literal variant with
bottom-right entry 2 failed the same check. This obstruction does not by
itself certify either competing factorization. The replay deliberately
excludes explicit NaN and infinity inputs from the scalar QR obligation.

In a follow-up seed-877 replay of historical descriptor `:1148`, both
sympy-Bela interfaces passed exact checks for the original and the mutation
changing the **top-right** entry from `0` to `1`. The second residual is
proportional to `2*k + 3`; it never vanishes for integer `k`. Exact
norm and projection identities certify both factorizations, and the
pinned reference still returns three columns on both inputs.

The seed-883 `:1759` replays with first entry 5 and 4 now have an
entry-by-entry certificate for both Bela interfaces. With
`g = EulerGamma` and first entry `h`, the first column has squared norm
`d = h**2 + g**(-4)`. The second residual has a nonzero second coordinate
`-5*h/(g**2*d)`, so the two normalized columns span the plane. The
certificate checks the third column's coefficients against their exact
projections, including the expanded positive denominators. SymPy's
third column still contradicts the dimension bound.

The seed-883 `:1857` replays with last column `(z**3, 0)` and `(z**2, 0)`
now have exact certificates for both Bela outputs. The leading columns
are `(3, 2*r)` and `(o, pi)`, so on the chart `3*pi != 2*r*o` they give
two nonzero orthogonalized columns. The certificate checks each entry
of `R`, including the last coefficient with its denominators expanded.
SymPy still returns three purported orthonormal columns. The certificate
does not claim that the reduced factors specialize at a vanishing pivot.

For history record `:379` and its `exp(102)` mutation, both Bela
interfaces now pass an exact check of every factor entry. On `z != 0`,
the second Gram residual's first coordinate is
`75*Abs(z)**2/(4*Abs(x)**2 + 100*Abs(z)**2)`, strictly positive. The two
normalized columns therefore span the plane, and the last column's
coefficients are exactly its Hermitian projections. The pinned reference
still returns three columns and fails the dimension bound.

### Reconstruction near a small but nonzero pivot

Hunt 4 revisited the original `:76` input with
`z = (5 - 5*sqrt(3))/2 + 1/10**6`. The exact leading determinant is
`1/10**6`, so the generic QR chart applies. The earlier two-column Bela
outputs had a reconstruction error exceeding 2,000 in the top-right
entry, independently enclosed by Arb. This is separate from the rank
obstruction in the three-column SymPy output. Expanding the Float offset
rounds the projection numerator and the norm differently; the repair
retains the exact stored dyadic `-5/2` throughout the affected symbolic
factorization.

The post-fix replay certifies both Bela factorizations on the generic
nonzero-pivot chart. A regression checks both a real and an imaginary
perturbation of the singular pivot; it does not claim correctness at
the singular pivot itself.
