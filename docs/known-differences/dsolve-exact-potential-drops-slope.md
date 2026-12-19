# `dsolve` drops the derivative in an integrating-factor potential

Replay seed: `tests/py/fuzz/document_seeds/dsolve-exact-potential-drops-slope.json`.

The pinned SymPy 1.14.0 `dsolve` returns implicit potentials for Abbasi
occurrences 4201, 4952, and 7941. Differentiating each reported relation
eliminates the integration constant but does not recover a derivative of
`y`. In fact, the following smooth local trials make the reported
potential constant while failing the original ODE. The arbitrary
integration constant can be chosen to equal the potential on that chart.

| Occurrence | Trial | Regular point | Original ODE residual |
|---|---|---|---|
| 4201 | `x` | `pi/4` | `1` |
| 4952 | `tan(x)/(2*x**2) - 1/(2*x)` | `pi/4` | `3 - 8/pi` |
| 7941 | `x**2*cos(x)/(x*tan(x) - 1)` | `pi` | `2*pi**2 + pi**4` |

For example, 4201 returns
`Eq(-Integral(x*tan(x)/cos(x), x) + Integral(y(x)*tan(x)/cos(x), x), C1)`.
For `y(x)=x`, the integrals cancel, so the relation holds with `C1=0`.
In the original `y'/tan(x) + y - x = 0`, the derivative contributes `1`
at `pi/4` instead.

The pinned witness `test_pinned_integrating_factor_potential_drops_the_derivative`
in `tests/py/solvers/ode/test_signed_integrating_factor.py` differentiates
the actual pinned returns and checks both the potential and ODE residuals.
The solver regressions separately substitute the corrected signed-factor
families into the original equations on both sides of a trigonometric pole.
