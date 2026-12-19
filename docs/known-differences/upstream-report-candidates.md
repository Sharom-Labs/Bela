# Integration witnesses with independent derivative checks

Each example includes a short reproducer and a derivative check away from
branch cuts.

- Bug 7 (sec restriction): the `trig_substitution_rule` case uses a different domain
  from the one encoded in the `test_manualintegrate_trig_substitution` fixture.
- Bug 6 with `integrate(sqrt(x)*(1 + x))`, which SymPy's
  `test_issue_4884` asserts, and `integrate(x/sqrt(2 - 3*x))`. The root
  cause is the `Abs(x) > 1` condition in `HyperRep._eval_rewrite_as_nonrep`.
- `integrate(log(t)/(1 + t), t)`: the derivative differs from the integrand on the
  positive real axis (legacy entry 9).
- Bug 9: `integrate(exp(x**3), x)` (wrong for every real `x < 0`) and
  `integrate(1/(x*sqrt(x**2 + 3)), x)` (wrong sign for `x < 0`); the root
  cause is `_meijerint_indefinite_1`'s polar treatment of `x`.
- Bug 11: `integrate(log(x**x), x) == x**2*log(x)/2 - x**2/4`, asserted
  by SymPy's `test_risch_integrate`, is wrong for real `x < -1`; the root
  cause is `_rewrite_logs`' unconditional `log(a**b) -> b*log(a)`.
- Bug 9 also covers `integrate(erfc(x**2), x)`, wrong for every real
  `x < 0` (`x = -3/11`: 0.334).
- Bug 8 with `integrate(sqrt(a + b*x)/x**2, x)`: wrong for every
  `-a/b < x < 0` even with `a, b > 0` (plain real calculus), and
  `integrate(1/(x*sqrt(a**2 + x**2)), x) = -asinh(a/x)/a`, wrong for every
  `x < 0`.
- Bug 8: `integrate(1/sqrt(a**2 - x**2), x)` returning `asin(x/a)` for
  generic `a` (root cause: atom-wise `polarify(to, lift=True)` in
  `_rewrite_single`), and `integrate(x*(c + x)**(1/3), x)`.
