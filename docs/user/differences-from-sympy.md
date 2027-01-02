# Differences from SymPy

sympy-Bela offers the API of SymPy 1.14. It aims to match the shape of expressions,
argument order, and printing wherever SymPy's answer is right, and departs from
it to correct or complete an answer. That is a goal, not a guarantee of full
coverage. For case-by-case details, see the
[known differences](../differences-from-sympy.md).

## What Bela adds

Bela has a z-transform and its inverse, which SymPy 1.14 lacks:

```python
from sympy_bela.sympy import symbols
from sympy_bela.sympy.integrals.transforms import inverse_z_transform, z_transform

n, z, a = symbols("n z a")
z_transform(a**n, n, z, noconds=True)  # z/(-a + z)
z_transform(a**n, n, z)  # (z/(-a + z), Abs(a), True)
inverse_z_transform(z / (z - 1) ** 2, z, n)  # n
```

It is the unilateral transform, the sum of `f(n)*z**(-n)` over `n >= 0`.
Without `noconds=True`, the result also gives the radius outside which the sum
converges, here `abs(z) > abs(a)`, and any further condition.

Extra options on SymPy's own functions use the `bela=` keyword. See
[what Bela adds](../differences-from-sympy.md#what-bela-adds-without-changing-sympy-behavior).

## What is not native, and what falls back?

- **Python-only is not the same as falling back to SymPy.** Python-facing
  features such as `lambdify` (which returns a Python callable), interactive
  display hooks and matplotlib plotting use Python code by design. Some of
  these features require optional Python packages. See the
  [Python-only inventory](../../just/native/native_coverage_python_only.txt).
- **Missing APIs do not silently load SymPy.** Using `import sympy_bela.sympy as sympy`
  only binds a name locally. If you use the process-wide `install_as_sympy`
  helper, install it before any SymPy import. Missing modules, such as
  `sympy.testing`, raise `ImportError` by default. To use a missing module
  from an installed copy of SymPy, you must explicitly allow that module
  subtree through the helper's `fallback` option. Additional dependencies
  without Bela twins also need to be allowed. This mixes the libraries and
  can produce incompatible objects; keeping the two in separate processes
  is safer for comparisons.
- **Not all results look the same.** Object identity and hash values are not
  compatibility promises. Symbol names are immutable. Some unimplemented or
  undecidable cases may remain unevaluated, and the Wolfram parser follows
  Mathematica conventions where they depart from SymPy's parser. The
  [compatibility overview](../differences-from-sympy.md) describes these and
  other limits, including differences in extreme numeric ranges.

## Verified corrections

Bela intentionally differs when an independent mathematical check supports
a different result. For example, a proposed root can fall outside
the original domain, or a purported antiderivative can differentiate to a
different expression. Each case note explains the scope and evidence. This
index follows the repository, so it can include notes that are newer than the
version you have installed. See [compatibility overview](../differences-from-sympy.md) for
what these checks can and cannot establish.

- [A product with a zero factor is sometimes nonzero](../known-differences/a-product-with-a-zero-factor-is-sometimes-nonzero.md)
- [`a**a` and `exp(a*log(a))` are not matched in Gruntz's leading terms](../known-differences/aa-and-expaloga-are-not-matched-in-gruntzs-leading-terms.md)
- [`Arch.remove_load` deletes discontinuities still used by other loads](../known-differences/archremove-load-deletes-discontinuities-still-used-by-other-loads.md)
- [`asin(coth(8)).is_extended_real` is sometimes True](../known-differences/asincoth8is-extended-real-is-sometimes-true.md)
- [Boolean equivalence simplification deletes positive infinity](../known-differences/boolean-equivalence-simplification-deletes-positive-infinity.md)
- [Boolean Xor simplification opens a closed interval endpoint](../known-differences/boolean-xor-simplification-opens-a-closed-interval-endpoint.md)
- [`Cable.apply_length` uses a difference of squares for distance](../known-differences/cableapply-length-uses-a-difference-of-squares-for-distance.md)
- [`Cable.change_support` checks load labels instead of coordinates](../known-differences/cablechange-support-checks-load-labels-instead-of-coordinates.md)
- [`Cable.remove_loads` cannot remove a distributed load](../known-differences/cableremove-loads-cannot-remove-a-distributed-load.md)
- [`charpoly` numerically orders symbolic block coefficients](../known-differences/charpoly-numerically-orders-symbolic-block-coefficients.md)
- [`checksol` forces parameters outside the original domain](../known-differences/checksol-forces-parameters-outside-the-original-domain.md)
- [CoordinateSymbol's Symbol cache overwrites its coordinate system](../known-differences/coordinatesymbols-symbol-cache-overwrites-its-coordinate-system.md)
- [Covariant derivatives depend on temporary-function cache state](../known-differences/covariant-derivatives-depend-on-temporary-function-cache-state.md)
- [`deltaproduct` of a sum without a simple delta recurses forever](../known-differences/deltaproduct-of-a-sum-without-a-simple-delta-recurses-forever.md)
- [`dsolve` drops a forcing branch in the positive Euler chart](../known-differences/dsolve-euler-chart-discards-piecewise-forcing.md)
- [E-series Weyl generator 1 is not a reflection](../known-differences/e-series-weyl-generator-1-is-not-a-reflection.md)
- [Factorial gamma ratios discard infinite polynomial specializations](../known-differences/factorial-gamma-ratios-discard-infinite-polynomial-specializations.md)
- [Root candidates near a floating-point secant pole](../known-differences/floating-secant-cancellation-invents-pole-adjacent-solve-roots.md)
- [Fractional-part limits erase a nonzero constant floor](../known-differences/fractional-part-limits-erase-a-nonzero-constant-floor.md)
- [G2 element order loses an initial fixed-point reduction](../known-differences/g2-element-order-loses-an-initial-fixed-point-reduction.md)
- [Domains of Piecewise branches in binomial antiderivatives](../known-differences/integrals-with-piecewise-branches-that-are-wrong-on-half-of-their-stated-region.md)
- [Limits through `li` drop the terms of its expansion at infinity](../known-differences/limits-through-li-drop-the-terms-of-its-expansion-at-infinity.md)
- [`manualintegrate`'s trig substitution compares non-real coefficients with 0](../known-differences/manualintegrates-trig-substitution-compares-non-real-coefficients-with-0.md)
- [Mathematica prefix decrement is rejected before FullForm fallback](../known-differences/mathematica-prefix-decrement-is-rejected-before-fullform-fallback.md)
- [Matrix-to-density conversion omits unit eigenvector scaling](../known-differences/matrix-to-density-unit-eigenvectors.md)
- [Mechanics smart substitution with Python integer values](../known-differences/mechanics-smart-substitution-with-python-integer-values.md)
- [Meijer-G antiderivatives that treat `x` as a polar number](../known-differences/meijer-g-antiderivatives-that-treat-x-as-a-polar-number.md)
- [Meijer G antiderivatives whose branches do not differentiate to the integrand](../known-differences/meijer-g-antiderivatives-wrong-inside-their-own-region-with-no-piece-to-keep.md)
- [`_mellin_transform` crashes when convergence strips cannot be ordered](../known-differences/mellin-transform-crashes-when-convergence-strips-cannot-be-ordered.md)
- [Mixed partial derivatives through compound arguments](../known-differences/mixed-partial-derivatives-through-compound-arguments-are-wrong.md)
- [ODE series omit required coefficients below the advertised order](../known-differences/ode-series-omit-required-coefficients.md)
- [`(oo + 1/sqrt(n)).is_extended_positive` is True for negative `n`](../known-differences/oo-1sqrtnis-extended-positive-is-true-for-negative-n.md)
- [Parametric `solve` keeps branch roots that fail at valid parameters](../known-differences/parametric-solve-keeps-branch-roots-that-fail-at-valid-parameters.md)
- [Particle initializer: cold-call `super()` error on Python 3.14](../known-differences/particle-super-none-cold-call.md)
- [Piecewise limits discard unknown or isolated equality branches](../known-differences/piecewise-limits-discard-unknown-or-isolated-equality-branches.md)
- [Polycyclic constructive membership can cycle instead of dividing exponents](../known-differences/polycyclic-constructive-membership-can-cycle-instead-of-dividing-exponents.md)
- [Printing under `evaluate(False)` shows `2/3**1`](../known-differences/printing-under-evaluatefalse-shows-231.md)
- [QR returns three orthonormal columns in two dimensions](../known-differences/qr-returns-three-orthonormal-columns-in-two-dimensions.md)
- [QR returns two orthonormal columns with only one-row support](../known-differences/qr-returns-two-orthonormal-columns-with-only-one-row-support.md)
- [Quantum matrix tensor products fail on empty axes](../known-differences/quantum-matrix-tensor-product-empty-axes.md)
- [Rational integration fails on numerators with algebraic coefficients](../known-differences/rational-integration-fails-on-numerators-with-algebraic-coefficients.md)
- [Real-decomposition rounding reenters without progress](../known-differences/real-decomposition-rounding-reenters-without-progress.md)
- [Real nonzero tanh overflows an unneeded zero probe](../known-differences/real-nonzero-tanh-overflows-an-unneeded-zero-probe.md)
- [Reciprocal-trigonometric zero candidates are undefined, not roots](../known-differences/reciprocal-trigonometric-zero-candidates-are-undefined-not-roots.md)
- [`risch_integrate` reads `log(a**b)` as `b*log(a)`](../known-differences/risch-integrate-reads-logab-as-bloga.md)
- [`Series.doit` drops state-space components after the second](../known-differences/seriesdoit-drops-state-space-components-after-the-second.md)
- [`solve` accepts product roots with nonfinite polynomial coefficients](../known-differences/solve-accepts-product-roots-with-nonfinite-polynomial-coefficients.md)
- [Solveset returns nonfinite points outside its complex domain](../known-differences/solveset-returns-nonfinite-points-outside-its-complex-domain.md)
- [`SymbolicSystem.constant_symbols` fails when time is absent](../known-differences/symbolicsystemconstant-symbols-fails-when-time-is-absent.md)
- [T's eighth power is an identity circuit](../known-differences/t-eighth-power-identity-search.md)
- [The degenerate piece of a Risch antiderivative drops a constant factor](../known-differences/the-degenerate-piece-of-a-risch-antiderivative-drops-a-constant-factor.md)
- [Domain conditions for the secant substitution in `manualintegrate`](../known-differences/the-sec-substitution-restriction-in-manualintegrate-is-wrong.md)
- [Unbounded real accumulation bounds erase complex factors](../known-differences/unbounded-real-accumulation-bounds-erase-complex-factors.md)
- [Upstream-reported correction adopted by Bela](../known-differences/upstream-reported-correction-adopted-by-bela.md)
- [The zero quantum matrix is scalar](../known-differences/zero-quantum-matrix-is-scalar.md)

### Investigation and reporting notes

These are not additional claims of fixed bugs.

- [Investigated cases without a confirmed difference](../known-differences/checked-and-not-bugs.md)
- [Investigated integral inconsistencies not fixed](../known-differences/investigated-integral-inconsistencies-not-fixed.md)
- [Integration witnesses with independent derivative checks](../known-differences/upstream-report-candidates.md)
