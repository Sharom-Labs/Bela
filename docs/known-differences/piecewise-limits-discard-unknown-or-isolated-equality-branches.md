# Piecewise limits discard unknown or isolated equality branches

SymPy 1.14 and the former native implementation both return **0** for:

```python
x = Symbol('x')
r = Symbol('r', real=True)
limit(Piecewise((1, Ne(r, x)), (0, True)), x, 0, dir='+-')
```

The correct limit is **1 for every fixed finite real r**. If r=0, the first
branch holds at every punctured-neighbourhood point. If r is nonzero,
choose a radius smaller than abs(r); the first branch again holds throughout
that punctured neighbourhood. Substitution at the centre is not an eventual
truth test. This is neither a branch convention nor a sampled guess. The
inline 384-bit Arb checker certifies **both** wrong answers at r=1456/1067:
the entire radius-2^-16 neighbourhood has discrepancy exactly one.

The finding began with legacy record `1794853540:143`. Its first branch is
c+1/3 under `Ne(r, exp(zeta(x,c)))`, with `tan(x**o)` as default. At the
recorded c=150/97,r=680/291,o=1, Hurwitz zeta's value at zero is -203/194.
Thus exp(zeta(0,c))<1<r, the condition remains true nearby, and the limit is
547/291, not the recorded reference zero. An independent whole-ball Arb
calculation verifies the strict separation, without either limit solver.
Actual property-preserving shrink: 60 attempts, cost23 to14, retains
`Piecewise((1, Ne(1, exp(zeta(x,c)))), (tan(x**o), True))`.
At c=1/679,o=3, zeta(0,c)=677/1358>0, so the entire certified neighbourhood
has first branch one, whereas the reference gives zero.

The source cause is `Piecewise._eval_as_leading_term`: it tests conditions
at x=0, skips unresolved ones, and can choose a false default. Native now
uses exact punctured-germ proofs for Eq/Ne. Finite Laurent polynomials with
a known nonzero coefficient have isolated zeros; an analytic germ with a
known nonzero value or first derivative is likewise nonidentically zero.
The sparse interpretation is reconstructed and checked against the actual
expression, so raw unevaluated products cannot invent exponents. Unknown
coefficients and essential singularities do not establish a proof.

A related series drops the possible zero base:
`series(cos(Piecewise((0,Ne(0,r**x)),(1,True))-harmonic(E)),x,0,6)`
with real r becomes `cos(harmonic(E))+O(x**6)` in 1.14. At r=0 and every
positive x, however, 0**x=0, so the exact constant is
`cos(1-harmonic(E))`. The dedicated regression independently separates these
constants with 384-bit Arb using H(E)=digamma(E+1)+EulerGamma; it does not
assume the whole complex disc is analytic. The audited reference germ
algorithm refuses the false default too. Native conservatively declines this
parameter-dependent series; that refusal is not a computed expansion.

**The full symbolic Hurwitz predicates remain unsupported in native.** Their
NotImplementedError is a conservative refusal, not a computed limit or a
passed numerical certificate. Only the independently proved linear-hole
case receives the scalar correction 0→1. `PIECEWISE_PUNCTURED_CORRECTIONS`
pins fourteen exact reviewed tuples, including the two Hurwitz and one zero-base
series conservative refusals; unknown keys pass through and reference drift
fails closed. A
temporary reference algorithm audit proves the germ or refuses to select
a default; it never returns a copied native answer. Raw flagged findings,
original/minimized inputs, precision and witness points remain in
`tests/py/fuzz/series/data/piecewise_limit_selfcheck.json`. No reference cache,
copied upstream assertion or TEST_EDITS entry is changed.

An ordered condition can be discarded in the same way. The inline checker
found `limit(Piecewise((7/3-y,hermite(o,e)<=3*x/2),(z,True)),x,1,dir='-')`.
The reference and former native result are both z. Use the valid polynomial
degree o=1 and even argument e=0, so H_1(0)=0. Throughout
`[1-2^-16,1]` the first branch holds. At y=65/97,z=971/485 its value is
484/291, not971/485; the exact discrepancy is **-493/1455**, independently
certified by384-bit Arb. The first automated witness used a negative Hermite
degree and was invalid; the referee now rejects that analytic continuation.
The corrected checker also certifies the original at degree5 / argument-4.

Actual property-preserving shrink,80 attempts and cost18→8:
`limit(Piecewise((0,o<=x),(z,True)),x,1,dir='-')`, with odd integer o.
At o=-1,z=2 the entire left neighbourhood has value0, not2. The negative
threshold is valid here because the minimum contains no Hermite function.
An undecided earlier condition cannot authorize a later branch or default.
Native conservatively refuses differing unresolved leading branches; an
identical leading term across all safe branches remains supported, without
using a fixed-parameter argument across a binder or trusting nested
uncertified Piecewise leading terms. The two exact reviewed tuples are
refusals, **not computed symbolic limits**. Originals, actual minimum,
wrong outputs and domain-valid witnesses are retained in
`tests/py/fuzz/series/data/piecewise_ordered_limit_selfcheck.json`.

One coupled legacy nseries reference also incorrectly returns O(0).
The original `(log(w)**acosh(x))*Piecewise((x,x>=z),(0,True))*5**p`
specializes at w=E,p=1,z=-1 to **5x** throughout a neighbourhood of zero.
Actual property-preserving shrink,57 attempts and cost20→10:
`acosh(x)*Piecewise((x,x>=z),(0,True))`. At z=-1 its normalized value after
exactly factoring x is acosh(x). On the **closed** interval `[0,2^-16]`,
384-bit Arb encloses this in `[1.57079 +/- 8.94e-6]*I`, bounded away from zero.
Thus the input is nonzero for **every** positive x in that neighbourhood,
which disproves O(0), not merely at a single sample. The former native
requested-order truncation is **not** claimed wrong, and its missing Order
alone is not credited. The generic native refusal is unknown, not a computed
series. Full original/actual-minimum outcomes, old native output and exact
factorization certificates are retained in
`tests/py/fuzz/series/data/piecewise_ordered_series.json`. Two exact reviewed
original/minimum pairs fail closed on reference drift.

At infinity, `limit(Piecewise((x,Eq(r,1)),(0,True)),x,oo)` is not
universally zero either: the allowed r=1 gives infinity, while r=0 gives
zero. 1.14 nevertheless returns zero. Native refuses the undecided generic
limit rather than choosing the default; the exact small-control tuple is
pinned separately. This is not a computed conditional limit.

The larger legacy consumer `1794811479:38` already raises NotImplementedError
in the reference. Native formerly returned a finite value by the same
unsafe default selection. Specialize r=z=1,k=y=0: its numerator is x+11/4
for all positive x, while Arb proves -8<D=Ai(5)-8<-7. The actual limit is
therefore negative infinity, not the captured finite2/(3D). Native now also
refuses this generic limit. The complete old value/input, small control and
three-seed current outcomes are retained; this safety repair is not claimed
as a successful computed symbolic limit or an additional reference defect.

The composed limit `limit(cos(Piecewise((1,Ne(x,0)),(0,True))),x,0)`
is likewise cos(1), not 1. Every punctured point has argument one; the
isolated centre cannot change its limit. Arb separates the two constants.
Four exact reviewed entries cover the existing domain regression's unused
positive/negative/general/numeric parameter variants, not four legacy fixes.

An x-independent Piecewise coefficient is also dropped once in a nested
Mod series (full original and old/reviewed outcomes are retained in
`tests/py/fuzz/series/data/piecewise_mod_series.json`). A temporary reference
algorithm retaining such coefficients independently reproduces the full
native series. At the interior witness x=1,y=k=2,r=p=2, the old constant is
wrong by -eta(2)=-pi**2/12. Arb evaluates the original nested remainders and
proves separation from the claimed constant; neither quotient is at an
integer boundary. This is a value error, not a printed-text discrepancy.

Direction-dependent real/imaginary identities are proved on the requested
ray using a fresh positive real coordinate, without changing user symbol
assumptions. Parameter-only conditions remain Piecewise instead of being
discarded. The existing binder-aware local branch selector also selects
proved equality germs before a surrounding function substitutes a Taylor
centre; the value at an isolated hole must not become its constant term.
No parameter-dependent pointwise proof is exchanged with a bound operation.
Nine punctured constant expansions in the meromorphic-domain
regressions now return `cos(1)+O(x**3)` (Ne) or `1+O(x**3)` (Eq)
where 1.14 raises NotImplementedError;
these are explicitly pinned native capabilities, **not** false reference
scalar answers or additional verified SymPy defects.

Hunt 4 combined an earlier order test with an isolated equality at the same
boundary. For `p = Piecewise((x, x < 0), (1, Eq(x, 0)), (x + 5, True))`,
the left germ is `x` and the right germ is `x + 5`, so the respective limits
are exactly 0 and 5. The point value 1 is irrelevant to either germ. Pinned
SymPy 1.14.0 returned 1 in both directions in the replay. Pre-fix sympy-Bela
returned 5 on the left as well as the right: after failing to decide the
preceding order test, its fallback chose the wrong germ. The engine now
uses the signed affine comparison on the requested ray before deciding an
isolated equality. Regression: `tests/py/series/limits/test_limit_piecewise.py`.

## Archived ordered branch with a nonreal limit (seed 48:180)

The reference returns `1/(r+k**2)` for the archived limit from below at
`x=1`. The numerator is
`Piecewise((atanh(r)+cos(o), 3*x/40 >= sech(k)*(e-z)), (x, True))`.
At `e=k=6`, `o=-3`, `r=2135/1261` and `z=-1163/1067` the first branch
holds throughout `[3/4,1]`. Indeed the first four positive Taylor terms
of `cosh(6)` give the strict lower bound `1+18+54+324/5`, and already
`(6-z)/(1+18+54+324/5) < 9/160 <= 3*x/40` on this interval. The constant
denominator `r+36` is positive. The true limit therefore has imaginary
part `-pi/(2*(r+36))` on the principal `atanh` sheet for `r>1`; the
returned fallback is real. This proves the discrepancy without relying
on either limit solver or the archived numerical enclosure.

Bela already declines the unspecialized limit and obtains the first
branch after this exact specialization. For the additional minimized
replay `Piecewise((0,x>=k),(x,True))`, `k=0` gives 0 and `k=1` gives 1
from the left. The reference's generic answer of 1 misses the first
fiber, and selecting the branch at the endpoint would miss the second.
Both archived outcomes and both original/minimized inputs are pinned in
`tests/py/fuzz/document_seeds/fuzz-123-limit-piecewise.json`. No new
runtime adoption is made.
