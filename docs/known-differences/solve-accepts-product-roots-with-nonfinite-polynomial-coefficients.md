# `solve` accepts product roots with nonfinite polynomial coefficients

The legacy backlog fuzzer minimizes a surviving finding to:

```python
from sympy import Symbol, zoo, tan, solve, nan
x = Symbol('x')
f = (zoo - x)*tan(x)
assert solve(f, x) == [0, zoo]  # SymPy 1.14, both candidates invalid
assert all(f.subs(x, root) is nan for root in solve(f, x))
```

The polynomial-only control `(zoo-x)*x` also returns `[0, zoo]`.
Neither expression has a complex root: at every finite complex x the
factor zoo-x is nonfinite, and multiplying by zero is undefined rather
than zero. At the two returned candidates, direct substitution gives NaN:
at zero the product includes zoo*0, and at zoo subtraction includes
zoo-zoo. This follows from the definitions, not from agreement between
solvers or a branch convention.

sympy-Bela's pre-fix product validator already rejects the zoo candidate for
the tangent witness, but incorrectly retains zero. Its polynomial-factor
shortcut skips zoo-x because it is polynomial in the solved variable,
despite its nonfinite coefficient. Bela now retains that shortcut only
when the factor has no literal nonfinite scalar; otherwise it substitutes
and checks finiteness exactly as for non-polynomial factors. The answer is
`[]`. Unknown parameter finiteness and inactive Piecewise infinities are
not blanket rejection grounds, and check=False keeps the unchecked formal
roots.

The recorded #30344 nan-sort master case `fa61e2b0606b529de`,
`solve(x*(x+oo)**2)`, has the same defect: its recorded answer
`[nan, Integer(0)]` contains no valid roots. At zero the squared factor is
infinite and the product is `0*oo = nan`; substituting NaN also gives NaN,
which is not in the finite complex solution domain. At every finite
nonzero x the squared factor remains nonfinite, so there are no other
finite roots. The answer is `[]`, not a restoration of the invalid master
candidates. Its original input and master outcome remain unchanged in
`nan_sort_cases.json`; an input-scoped verified correction pins that
exact wrong tuple and rejects reference drift. Independent substitution,
NaN-domain rejection and finite-coefficient controls accompany the guard.

The two unchanged minimized reference calls, the original floating-point
backlog case, the recorded nan-sort master case, and their exact wrong/right
outcomes are pinned in
`verified_sympy_bugs.SOLVE_NONFINITE_CORRECTIONS`.
No guarded upstream assertion contains the two minimized witnesses, so they
need no `TEST_EDITS`. The nan-sort JSON guard uses the same verified-bug
mechanism directly, without rewriting an actual result or an upstream body. This extends candidate-domain safety beyond the existing
#30567/#30775 adoption; it does not claim that master fixes this case.
Remove the reviewed wrong-reference entries when the target SymPy version
fixes it.

<a id="symbolicsystem-constant-symbols-missing-time"></a>

The seed-883 history replay of `findings-500aa6a54.jsonl:1811`
returns `[0.0, zoo]` for
`r*(zoo - 2.0*x)*sin(1/3)*tan(x)**2` and `[zoo]` after mutating the
power of `tan` to zero. For any finite `x`, the affine factor is complex
infinity. Multiplying by a finite nonzero factor leaves it nonfinite;
a zero factor instead gives an undefined product. In particular, at
`x=0, r=1` the original product is undefined, and `zoo` is outside the
finite complex solution domain. Both Bela interfaces return no roots.

A seed-877 literal-free mutation gives `solve(2*x*x**I, x)`. Pinned
SymPy 1.14 returns `[0]`, but `0**I` has no scalar value: along the
positive real axis the power oscillates. At each nonzero finite `x`,
`x**I = exp(I*log(x))` is nonzero, so the finite solution list is empty.
Both Bela interfaces return the empty list.
