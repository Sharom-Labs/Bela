# Principal inverse branches in named ODE methods

Replay seed: `tests/py/fuzz/document_seeds/dsolve-hinted-inverses-lose-principal-orientation.json`.

The following pinned 1.14.0 answers match the original sympy-Bela default
`candidate_srepr` byte for byte. The named calls reproduce the returns
without waiting on default hint discovery. Each check substitutes into
the original ODE; there are no initial conditions.

| Corpus ID | Pinned hint | Regular counterexample |
|---|---|---|
| 4418 | `1st_exact` | For `(x-sin(y)*cos(y))*sin(y)*y'+cos(y)=0`, differentiate the returned level relation at `(x,y)=(1,2*pi/3)`. Its `y` partial is finite and nonzero; the inferred slope gives residual `-1/4`. |
| 7326 | `nth_order_reducible` | For `k-y''/(1+y')**(3/2)=0`, set `k=C2=1`, `x=0` in `C1-x-4/(k*(C2+k*x))`. Then `y'=3`, `y''=-8`, and the residual is `2`. |
| 18121 | `nth_order_reducible` | For `y''-sqrt(1-(y')**2)=0`, the returned `C1-cos(x+C2)` at `x=pi, C2=0` has `y'=0`, `y''=-1`, giving residual `-2`. |
| 11923 | `lie_group` | For `y'+x**2*(I*sqrt(6*y-x**3)+1/2)=0`, specialize `x=1, C1=-I` in the returned Lambert W branch. The independent checker uses 192-bit complex balls with the exact stored dyadics for float atoms; the real residual lies between `2.03` and `2.04`, and the principal radicand is off the cut. |

The repairs retain the signed secant potential, retain the reciprocal
slope's principal guard, restrict the sinusoid to its principal
orientation, and integrate the complex radical without squaring a
Lambert inverse, respectively. Tests live under `tests/py/solvers/ode/`.

## Circular curvature (19789)

For `m*y''/sqrt(1+(y')**2)+(y')**2+1=0`, the pinned
`nth_order_reducible` hint returns two circular arcs. Set `m=1` and
`C1=C2=0`; the first branch is `-sqrt(1-x**2)` near zero. The
radicand and every original divisor are regular there, but `y'=0`
and `y''=1` at zero, so the residual is `2`. The corresponding
Bela default branch differs in its parameterization but has the
same refutation at this specialization. The exact pinned witness is in
`tests/py/solvers/ode/test_curvature_principal_circle.py`.

## Quadratic-coefficient Bernoulli postprocessing (14042)

For `(1-x**2)*y'-(2*x+2)*y-y**(5/2)=0`, supply the differentiated
Bernoulli first integral for `y**(-3/2)` to pinned SymPy 1.14.0's
`odesimp(..., hint="Bernoulli")`. The full default call timed out;
this witness isolates the pinned postprocessing step that inverts the
already integrated principal power. The test checks the differentiated
first integral before calling `odesimp`, then substitutes returned
branches into the original ODE. At `x=2`, `C1=(24-3*log(3))/32`, one
returned sibling gives `2*2**(2/3)*(-1+sqrt(3)*I)`; the matching
Bela refutation has the conjugate residual. Both are off the cut
with a positive local real base before the sibling multiplier is applied.
See `tests/py/solvers/ode/test_bernoulli_principal_potential.py`.

## Coordinate-dependent almost-linear substitution (23881)

For `x*y**2+y-x*(2*x*y+1)*y'=0`, pinned SymPy 1.14.0's
`AlmostLinear` matcher and `odesimp(..., "almost_linear")` give the
same two quadratic branches, byte for byte, as Bela default before
this repair. This witnesses the named pipeline, not a successful
pinned default run (which chooses `factorable`). The substitution
`b=x*y**2+y` depends on `x`: its total derivative contains the extra
term `y**2` in addition to `(2*x*y+1)*y'`. At `C1=3, x=1`, the
first returned branch gives residual `9/4` in the original equation.
The Rust repair uses the verified invariant in `u=x*y` and checks the
two equilibria separately. Reproduce with
`tests/py/solvers/ode/test_monomial_rational_invariant.py`.

## Algebraic inversion after clearing a slope divisor (11812 and 20749)

The Bela compatibility path cleared the denominators of two slope
children. Pinned SymPy 1.14.0 `NthAlgebraic` plus `odesimp` on those
same numerators returns byte-identical wrong curves in both cases.
This isolates the named numerator inversion, not a successful pinned
default solve.

- **11812:** the returned branches lie on `a**2*sqrt(x**2+y**2)=x**2`,
  the excluded slope divisor. At `a=1, x=5/4` the first curve has
  residual `1875/256` in the original undivided ODE. The Rust polar
  charts avoid division by this coefficient entirely. The pinned
  witness is in `tests/py/solvers/ode/test_radial_tangent_chart.py`.
- **20749:** the numerator evaluation admits `y=0` after clearing `3*y`.
  On this curve the original equation instead gives `-x**2`. Pinned
  default classification does not choose `factorable` on these
  normalized children. The matcher regression checks that difference
  separately from a full solve.
