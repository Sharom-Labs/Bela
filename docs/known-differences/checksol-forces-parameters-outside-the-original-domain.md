# `checksol` forces parameters outside the original domain

For integer k of unknown sign, SymPy 1.14 raises `TypeError: Invalid NaN
comparison` from `solve(x**sqrt(-k), x)`. Native previously returned `[]`.
Neither behavior correctly preserves this problem's conditional candidates:
for every negative integer k, x=0 is an exact root. In particular, k=-1
reduces the equation to x=0.

The legacy input `1794708740:198` is
`sqrt(cot(x))**sqrt(-k)`. Its actual 40-attempt shrink (cost 11→9, not a constructed
control) removes the outer square root and cotangent, giving `x**sqrt(-k)`.
For negative k, the original has the exact root x=pi/2, since
cos(pi/2)=0 and sin(pi/2)=1. The input constructors agree before solving.

The unvalidated solver candidates are `acot(0**(1/sqrt(-k)))` and
`0**(1/sqrt(-k))`. Their zero-base powers encode their defined parameter
domain; they are **not unconditional finite roots for every k**. The existing
solve convention keeps conditional symbolic candidates when validation is
undecidable; it does not discard a branch valid on a permitted parameter
domain (see the pass-7 review of parametric solve candidates).

During validation, `posify` replaces k with a positive Dummy. The previously
held residual `(0**(1/sqrt(-k)))**(c*sqrt(-k))`, c=1/2 or 1, becomes NaN.
This changes the permitted sign of k and leaves the root's defined domain.
A numerical comparison of that NaN raises in 1.14; Native's adopted numeric-
NaN rejection (#30866) instead returned False and dropped the candidate.
That positive-domain failure cannot disprove the negative-domain root.

Native now returns unknown for this *conditional zero-power residual* when
forced positivity introduces an illegal value. It requires a zero power with
an exponent not known nonpositive/nonreal, or a nested zero power with such
exponents and an exact positive rational product of the exponents. On their positive real domain the residual is
exactly zero by the definition of positive powers. This is not a blanket
NaN waiver: logarithms of these zeros remain genuinely undefined, the entire
#30866 regression stays required, and existing illegal candidates still fail.

A scoped inspected Source `checksol` correction applies that same
mathematically justified rule before the NaN comparison. Its complete
original/minimum solve outcomes are pinned in
`tests/py/fuzz/solvers/data/parametric_checksol_domain.json`, including authentic
before/after probe signatures. Literal baseline drift fails closed;
unreviewed keys are untouched. Regression tests prove exact roots over an
entire negative-integer symbol domain and concrete negative specializations,
check unknown versus false directly, and require Source restoration.
