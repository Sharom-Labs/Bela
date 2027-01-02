# `_mellin_transform` crashes when convergence strips cannot be ordered

Rubi example 8.6 #179 exercises a Mellin transform with convergence-strip
bounds whose order is not known.

```python
>>> integrate((c + d*x)**m*uppergamma(3, a + b*x), x)
AttributeError: 'LazyExceptionMessage' object has no attribute 'startswith'
```

`_mellin_transform` sorts the candidate strips by
`(a - b, count_ops(aux))`; with symbolic bounds (`-oo < re(m) - 1`) the
comparison raises `TypeError`, and `cacheit`'s handler around
`_rewrite_single` calls `args[0].startswith` on SymPy's lazy relational
message, raising `AttributeError` out of `integrate`. A transform whose
strip cannot be chosen is no transform: sympy-Bela raises the documented
`IntegralTransformError('Mellin', ...)`, so `mellin_transform` stays
unevaluated and `_rewrite_single` moves on
(`crates/bela-core/src/integrals/transforms/mellin.rs`). The integral above
now returns `exp(-a)` times a sum of unevaluated integrals of
`(c + d*x)**m*exp(-b*x)` times the expanded polynomial, which is
`uppergamma(3, z) = (z**2 + 2*z + 2)*exp(-z)` integrated term by term.
The fuzz cases `integrate(exp(x)*(x + 1)**(1/y), x)` and
`integrate(x + exp(x)*(x + 100)**(k/y), x)` (integer `k`), where SymPy
raises the same `AttributeError`, stay unevaluated, and
`integrate(-5.225*r*x + exp(x - 7)*(x + 100)**(k/y), x)` (real `r`) is
`-5.225*r*x + (x + 100)**(k/y)*exp(-107)*uppergamma(k/y + 1, -x - 100)/(-x - 100)**(k/y)`,
whose derivative is the integrand (`d/dx uppergamma(s, -u) = (-u)**(s - 1)*exp(u)`
and `u**c/(-u)**c` is locally constant); `test_fuzz_exceptions` pins them
as reviewed divergences.

The same fix changes three existing `test_fuzz_exceptions` witnesses from
`AttributeError` to mathematical results. Their exact old and new outcomes
are pinned in `verified_sympy_bugs_declined.json` (bug 27), not excluded.
For `exp(x)*(x+1)**(1/y)` and `x+exp(x)*(x+100)**(k/y)`, the results are
formal integrals whose derivatives are exactly their integrands. The composed
floating witness returns its linear antiderivative plus
`exp(-107)*(x+100)**p/(-x-100)**p*uppergamma(p+1,-x-100)`, where `p=k/y`.
Away from the powers' cuts the prefactor ratio has derivative zero, and
`d uppergamma(p+1,-x-100)/dx = (-x-100)**p*exp(x+100)`, giving the original
`exp(x-7)*(x+100)**p`. Independent SymPy differentiation checks the formal
integrals exactly and this result at eight complex parameter/point witnesses
to relative error below `1e-50`; see
`tests/py/guards/core/test_verified_mellin_references.py`. No integral implementation
was changed for these reference adoptions.

The same crash affects the fuzz witnesses `exp(x)*(x+1)**(1/y)`,
`x + exp(x)*(x+100)**(k/y)` and the shifted 203-bit Float/incomplete-gamma
variant in `test_fuzz_exceptions.py`. The main refresh fixed their native
behavior but left those three exception comparisons expecting the upstream
crash. `MELLIN_STRIP_CRASHES` now pins both that exact exception outcome and
the reviewed native srepr for each input. Live upstream crash regressions
and independent SymPy differentiation of every native answer (including the
explicit incomplete-gamma answer) prove zero derivative residual. No upstream
test is edited, so `TEST_EDITS` is unchanged.

Numbers 25 to 27 were allocated after merging `gated`, whose highest number
was 24.
