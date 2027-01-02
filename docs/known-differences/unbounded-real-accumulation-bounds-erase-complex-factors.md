# Unbounded real accumulation bounds erase complex factors

SymPy 1.14's `AccumBounds(-oo, oo).__mul__` returns the receiver before
checking whether the other operand is real. Thus both `I*AccumBounds(-oo,
oo)` and `AccumBounds(-oo,oo)*I` return the same **real** bounds. A generic
complex symbol is also discarded.

## Independent evidence

The class documentation defines these bounds as the extended real line,
not the whole complex plane. Its member 1 maps to I under multiplication by
I. No exclusively real result can contain that image. A 384-bit Arb complex
ball for this witness has imaginary part exactly 1, strictly separated from
zero. This is not a disagreement about branch cuts or printing.

The same unconditional return erases the formal dummy used by `_osborne`
in the hyperbolic-to-trigonometric round trip. For example:

```python
from sympy import AccumBounds, Symbol, cosh, oo, simplify
x = Symbol('x')
simplify(x*cosh(AccumBounds(-oo, oo)))
# x*AccumBounds(-1, 1)
```

Choose x=1 and the real member 2 of the input bounds. Arb certifies
`cosh(2)>1`, which the output excludes. The original backlog expression
contains a square root of this cosh factor; choosing x=1,m=0 makes its
other factor `sqrt(EulerGamma)>0`. Since `sqrt(cosh(2))>1`, the original
output likewise excludes a valid positive real image.

## Correction and scope

Absorb a scalar into the full real bounds only when it is known extended
real. Otherwise use the existing multiplication fallthrough, which holds
unknown/complex products and retains the existing Order behavior. Keep the
established zero and real-infinity conventions unchanged. sympy-Bela applies
this guard in its core bounds arithmetic; no adapter special cases are used.

The scoped reference helper changes only this source branch, with the
original sympification decorator and both reflected aliases preserved.
The whole original/minimized simplify calls match this corrected source.
Their `[0,oo]` factor is a **widening**, not the exact cosh image: the class
explicitly permits loss of dependency when bounds are repeated. No exact
lower-bound or point-valued numeric certificate is inferred from it.

Regression and literal, input-scoped corrections:
`tests/py/calculus/test_accumbounds_real_scalar.py`,
`tests/py/calculus/data/accumbounds_real_scalar.json`, and
`tests/py/support/verified_sympy_bugs/calculus.py`.
The broader core scope additionally exercises 17 composed observations:
11 power-derivative results (including old source AttributeErrors) and six
factor/gcd extraction results. The same inspected real-scalar source guard
reproduces each complete native result; no error is waived generally. Their
literal pairs are in `tests/py/fuzz/core/data/bounds_scalar_compositions.json`,
with regressions in `test_real_bounds_scalar_compositions.py`. For a finite
complex witness choose the interval base A=2 and x=I: Arb certifies positive
imaginary part for `A**x*log(A)**order`, order 1,2,3. Factor extraction with
left=0, right=1 and common factor I likewise cannot yield only real values.
These are consequences of the same guard, not 17 additional legacy findings.

A further 34 complete complex-decomposition, hyperbolic and Fu observations
are pinned in `tests/py/functions/data/bounds_scalar_compositions.json`.
Each matches the identical scoped source guard; existing tests consult only
its literal input keys. Finite Arb witnesses certify the imaginary images
`tanh(i*pi/4)` and `coth(i*pi/4)`. Their imaginary-periodic sequences supply
nonreal accumulation points at imaginary infinity. Likewise `tan(i+pi*n)`
has the nonreal value `i*tanh(1)`, contradicting a real-only interval for the
corresponding tangent transformations. Undefined `sec(oo)/0` observations
are recorded solely as algorithm/protocol outcomes, not as computed finite
wrong answers. No further legacy finding is credited by these comparisons.

Another 44 composed matrix observations (40 determinant and four RREF
operator-dispatch cases) use the same inspected guard, with literal original
and corrected outcomes plus authentic guard hits in
`tests/py/matrices/data/bounds_scalar_compositions.json`. For a diagonal
matrix with entries x and A, choosing x=I and the admissible member A=1
gives determinant I, which cannot belong to the raw real-only result.
The interval-valued RREF observations still contain duplicate pivot indices:
they attribute this scalar correction only, and do **not** certify RREF
validity over intervals or resolve the remaining RREF backlog cases.
No additional legacy finding is credited.

Legacy intake: `1794829434:268`. This is an existing differential finding,
not a new self-check finding (the scalar Arb evaluator does not evaluate
an `AccumBounds` as though it were a point).

## Round-33 operator compositions

A Source-only audit of all 257 calls in six older dispatch-test files finds
exactly 64 changed observations under the **same** inspected multiplication
guard: 24 Function nseries, six Mul nseries, 22 constant antiderivative calls,
five AddWithLimits factor calls, six binomial/coefficient calls and one
matrix root-formula call. Complete literal old/corrected observations and
authentic non-extended-real scalar guard hits are pinned in
`tests/py/calculus/data/bounds_gate33_compositions.json`. Native was compared
only after this independent capture; it matches all 257 corrected Source
observations, including the 193 unchanged ones. Existing dispatch tests change
only the 64 exact reviewed input keys; unlisted keys remain unchanged and
Source drift fails closed. No new engine exception, output-derived expectation or TEST_EDITS
change is introduced.

There are independent domain obstructions for these families. Selecting the
admissible bound member b=1 gives the constant primitive F(x)=x; F(I)=I is
not real. The one-term specialization of the factored sum is likewise x.
For the log primitive, 384-bit Arb integration of 1/log(z) along the segment
2 to 2+I/4 certifies a positive imaginary increment (the segment avoids the
log cut and log(z)=0). An everywhere-real primitive cannot have that increment.
The genuine analytic control 1/(I+x) has constant series coefficient -I.
For the affected 3x3 matrix, selecting its full-real-bound entry b=0 and
x=I gives determinant -I; its eigenvalues cannot all be real.

These are **scalar operator/domain proofs**, not a certification of Taylor
series for oscillatory infinity or of Cardano over an interval coefficient
field. The synthetic Function/Legendre and interval-matrix observations are
retained as dispatch/protocol observations only. Their complete expressions
are checked against the original guarded Source algorithm, not asserted to
be mathematically valid analytic expansions or complete interval root sets.

Two Legendre observations introduce derived Dummies whose numeric identities
depend on Python's hash secret. Their literal evidence retains every term and
the Dummy alias topology, ignoring only numeric Dummy identities. For those
two exact keys the current Source algorithm is rerun under the same guard to
bind its identities to the process; Native output is never consulted. The
public Dummy counter is not reset, actual expressions are not rewritten,
and the remaining 62 corrections are direct complete literal observations.
No additional legacy finding is credited by this gate repair.

Two further power variants also lose valid images: at `x=1, m=0`,
`(EulerGamma*cosh(2))**(3/2)` exceeds the returned positive endpoint,
while its reciprocal-square-root counterpart is smaller than every
positive value in the returned reciprocal-square-root range. Negative
inputs to the clipped reciprocal square root give imaginary values
instead. These are one-sided refutations of the pinned reference,
not exactness certificates for the wider Bela bounds.
