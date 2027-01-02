# Parametric `solve` keeps branch roots that fail at valid parameters

Found by the Arb referee and confirmed independently with
SymPy 1.14's own substitution and `N(..., 20)` at the witnesses. sympy-Bela
reproduces SymPy's answers; **not corrected yet** (no comparison test
pins these, so no verified-bug entry is needed until a correction lands).

- `solve(-x*p*(x/4 + k + log(x))*(y - 5/6 + x + (1/3)**x), x)` returns 8
  roots. At `k=1, p=175/194, y=389/1067`, the four `LambertW` roots with
  coefficients `(+-3**(1/6) +- 3**(2/3)*I)` (the complex sixth roots of
  unity times `3**(1/6)`, from raising `(1/3)**x` to the sixth power in the
  bivariate/Lambert path) and the real-branch root with `+3**(1/6)` leave
  residuals of 0.25-0.64; only the `-3**(1/6)` root and
  `4*LambertW(exp(-k)/4)` vanish (the root `0` makes the product
  `0*log(0)`, `nan`).
- `solve(12/y + x**(3/2) - pi**2*cosh(2**64 + 1) - p, x)` returns
  `A**(2/3)` and `(omega*A**(1/3))**2` for both nonreal cube roots of
  unity `omega`, `A = p + pi**2*cosh(2**64 + 1) - 12/y`. With the
  principal branch of `x**(3/2)`, only `A**(2/3)` satisfies the equation
  for real `A > 0` (`y=1/485, p=11747/10670`); the other two give
  residuals of the size of `A` itself.
- `solve(x*(y + 1/2 + r) + log(x - 1/2), x)` returns four `LambertW`
  roots built from `exp(-2*r - 2*y)**(1/4)`; at `r=-1357/485, y=1/3 + 2*I`
  three of them leave residuals of `-I*pi/2`, `I*pi/2` and `-I*pi`
  (logarithm branch), only one vanishes.

Mechanism: the inversion raises both sides to an integer power (or takes
all roots of unity for a rational power) to reach a polynomial or
`LambertW` form, and `checksol` cannot decide the candidates while
parameters are symbolic, so every branch is kept. A correction would need
to keep only the branches valid for the parameters' assumptions (or the
principal branch of the original power/log), which changes SymPy's output
shape; it is a policy decision for the solve owner, recorded here.

**Pass 7 review** (`fix/fuzz-findings-7`, the referee's witnesses rechecked):
in all three cases above, the validity of the kept roots depends on the
parameters' values allowed by their assumptions (unrestricted `k`, `p`, `y`,
`r`: complex), so each root is a solution for some parameter values and SymPy's
convention of returning candidates stands; dropping them would make Bela wrong
elsewhere. Where the assumptions do decide it, SymPy's `checksol` already drops
the invalid branches (`solve(x**(3/2) - a, x)` with `a` positive gives only
`a**(2/3)`), and Bela agrees. One related case is specific to Bela: with `b`
real and nonzero, `solve(x**(3/2) - a - 1/b**2, x)` gives SymPy 1.14's single
correct root `(a*b**2 + 1)**(2/3)/Abs(b)**(4/3)`, while Bela (like pinned
master) returns three candidates built from `b**(4/3)`, because the adopted
master `roots_binomial` (#28189, see `docs/known-differences.md`) factors the
coefficient ratio before taking the cube root; for each sign of `b` exactly
one of the three is a solution. Not changed: it follows the adopted master
correction, and which root is valid depends on the sign of `b`.

## Missing zero-slope solution

For the third equation, there is a separate completeness failure, not
merely a branch that is invalid for some parameter values. At `r=0`,
`y=-1/2`, the linear term vanishes, and `log(x - 1/2)` has the exact
root `x=3/2`. All four stored formulas specialize to `nan`, because
Lambert inversion divides by the slope. This was refuted on all three
pre-fix interfaces in the seed-883 replay.

Both Bela interfaces now decline the unspecialized finite-list request
for this equation. After specialization, `solveset` returns `{3/2}`; see
`tests/py/solvers/solvers/test_solve_affine_log_zero_slope.py`.
