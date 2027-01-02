# `dsolve` returns unchecked explicit branches after separation and inversion

The following outputs on the Abbasi report match between pinned SymPy
1.14.0 and sympy-Bela compatibility. A residual on one sibling is sufficient
for verification; these witnesses assess the specific branches shown below.

- **5135:** For `x**2*acot(y/x) + x*y*y' - y**2 = 0`, `y=0` is not a
  solution. At `x=1` the original ODE has residual `pi/2`.
- **5283:** For `2*x*(1-y**2)*y + (x**2+1)*(y**2+1)*y' = 0`,
  the plus-root branch has `y=2, y'=1` at `x=1, C1=0`. This gives
  residual −2 at a regular point.
- **5339:** For `(x-2*sqrt(x*y))*y' - y = 0`, the plus-W branch is
  `y=exp(C1+2*W(sqrt(x)*exp(-C1/2)/2))`. Set `x=1` and
  `C1=-2*log(4*log(2))` so the principal W argument is `2*log(2)` and
  `W=log(2)` exactly. The curve value is `1/(4*log(2)**2)` and its slope
  is `y*log(2)/(1+log(2))`. The original residual is
  `-1/(2*(1+log(2))*log(2)**2)`. The point is regular in the positive
  real chart, with no ambiguity of either principal branch.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x, C1 = s.symbols("x C1")
y = s.Function("y")(x)
d = y.diff(x)
base = s.log(2)
cases = [
    (x**2*s.acot(y/x) + x*y*d - y**2, 0, s.pi/2),
    (2*x*(1-y**2)*y + (x**2+1)*(y**2+1)*d, 0, -2),
    ((x-2*s.sqrt(x*y))*d - y, -2*s.log(4*base), -1/(2*(1+base)*base**2)),
]
for ode, k, expected in cases:
    solution = s.dsolve(ode, y)
    branch = solution[-1] if isinstance(solution, list) else solution
    p = branch.rhs.subs(C1, k)
    residual = ode.xreplace({y: p, d: p.diff(x)}).subs(x, 1)
    residual = residual.subs(s.LambertW(2*base), base)
    assert s.simplify(residual - expected) == 0
```

## Squaring a slope relation drops its sign (rows 5689 and 5691)

For `a*y' - x + sqrt(1+y'**2) = 0` (5689), pinned SymPy and Bela
return identical branches. At `a=2, x=1`, the derivative of the second
branch is `4/3`; `sqrt(1+y'**2)=5/3`, so the original residual is `10/3`.
Here the sign of `x-a*y'` is negative, even though it equals the
nonnegative square root in the unsquared equation.

For `sqrt(1+y'**2) - x*y' = 0` (5691), the two engines differ in the
reported domain, but both include a wrong sign. Bela selects `x>1`:
its minus-log branch has `y'=-4/3` at `x=5/4`, hence residual `10/3`.
Pinned SymPy selects `-1<x<1`: its plus-log branch has `y'=-5*I/4`
at `x=3/5`, so the original principal square root is `3*I/4` and
its residual is `3*I/2`. The log branch itself is regular there.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x, a = s.symbols("x a")
y = s.Function("y")(x)
d = y.diff(x)
od1 = a*d - x + s.sqrt(d**2+1)
od2 = s.sqrt(d**2+1) - x*d
p1 = s.dsolve(od1, y)[-1].rhs.subs(a, 2)
p2 = s.dsolve(od2, y)[-1].rhs
assert p1.diff(x).subs(x, 1) == s.Rational(4, 3)
assert p2.diff(x).subs(x, s.Rational(3, 5)).simplify() == -5*s.I/4
assert od1.xreplace({d: s.Rational(4,3)}).subs({a: 2, x: 1}) == s.Rational(10,3)
assert od2.xreplace({d: -5*s.I/4}).subs(x, s.Rational(3,5)) == 3*s.I/2
```

## Repeated occurrences and a third-order reduction

Rows 6841, 6892, and 6893 repeat the defects of 5339, 5689, and 5691,
respectively. The original residual is negated in the first two repeats,
and multiplied by `-1/x` in 6893. Thus the same points refute them.
Row 6898 returns both signs of `sqrt(x*(C1-x))` for
`y-x*y'-x*sqrt(1+y'**2)=0`. At `x=1, C1=2` the minus branch has
`y=-1, y'=0`, giving residual −2. The pinned answer is byte-identical.

For row **6821**, let `v=y''` and `v'=y'''`. The equation is
`(1-v')*sqrt(1+v**2)-v*v'=0`. Pinned SymPy's result has
`v=(z-1/z)/2`, `v'=(1+1/z**2)/2`, where `z=x+C2`. Bela prints a
renumbered and differently arranged family with `z=x-C3`. At `z=-2`
(on a regular complex log chart), `v=-3/4` and `v'=5/8`; the original
residual is **15/16**. This is not a disagreement on the value of the
arbitrary constant: the reduction replaced a principal square root by
an algebraic expression with the wrong sign when `z<0`.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
v = y.diff(x, 2)
dv = v.diff(x)
ode = (1-dv)*s.sqrt(1+v**2)-v*dv
p = s.dsolve(ode, y).rhs.subs({"C1": 0, "C2": -2, "C3": 0})
a, b = p.diff(x, 2).subs(x, 0), p.diff(x, 3).subs(x, 0)
assert (a, b) == (-s.Rational(3, 4), s.Rational(5, 8))
assert ode.xreplace({v: a, dv: b}).subs(x, 0) == s.Rational(15, 16)
```

## Additional principal-power and inverse-branch witnesses

The following six occurrences have the same printed answer and `srepr`
in SymPy 1.14.0 and the measured Bela build. Denote the dependent
variable by `y`, `d=y'`, and `k=C1`. The residual column uses the original
ODE as written, not a squared or cubed reformulation.

| Row | Input residual | Returned branch or equivalent form | Witness point | Exact residual |
| --- | --- | --- | --- | --- |
| 7254 | `d+y-x*y**(2/3)` | `(k*exp(-x/3)+x-3)**3` | `x=1, k=0` | `4-4*(-1)**(2/3)` |
| 7403 | `d-3*x**2*(1+y**2)**(3/2)` | `-(k+x**3)/sqrt(1-(k+x**3)**2)` on the real chart | `x=1/2, k=0` | `-256*sqrt(7)/441` |
| 7423 | `d+(3-x)*(y+1)**(2/3)` | `(k/3+x**2/6-x)**3-1` | `x=0, k=-3` | `-3+3*(-1)**(2/3)` |
| 7578 | `d-2*y**(2/3)` | `(2*x/3-4/3)**3` | `x=0` | `(32/9)*(1-(-1)**(2/3))` |
| 7943 | `(x-atan(y))*d+1+y**2` | `tan(x+1+W(k*exp(-x-1)))` | `x=pi/4, k=0` | `pi*(1+tan(pi/4+1)**2)` |
| 7966 | `y-2*d-sqrt(1+d**2)` | `x-2*log(sqrt(y**2+3)+2*y)+asinh(y/sqrt(3)) = C1` | `x=1, y=0, C1=1-log(3)` | `-4/sqrt(3)` |

Negative bases in the first, third and fourth tests use the principal
complex power, not a real cube root. The derivatives in the second and
fifth tests are regular at the chosen points. In 7966, the log argument
is positive; the partial derivatives of the implicit left side are
`1` and `-sqrt(3)`, giving slope `1/sqrt(3)` contrary to the ODE.

### More repeats across books

| Row | Original residual | Returned branch | Witness | Residual |
| --- | --- | --- | --- | --- |
| 8675 | `y'-3*y**(2/3)`, with `y(2)=0` | `(x-2)**3` | `x=1` | `3*(1-(-1)**(2/3))` |
| 8684 | `y'/sqrt(y)+1/sqrt(x)` | `(C1/2-sqrt(x))**2` | `x=1, C1=0` | 2 |
| 8685 | `y'/sqrt(1-y**2)+1/sqrt(1-x**2)` | `sin(C1-asin(x))` | `x=0, C1=pi` | 2 |
| 8699 | `y'-2*sqrt(2*x+y+1)` | `-2*x+(1+W(C1*exp(-x-1)))**2-1` | `x=C1=0` | −4 |
| 8723 | `(-x+2*sqrt(x*y))*y'+y` | Same plus-W branch as 5339 | Same point as 5339 | `1/(2*log(2)**2*(1+log(2)))` |

Pinned SymPy 1.14.0 returned identical expressions. Although the first
polynomial meets the initial value, it is advertised on the unrestricted
chart and fails on the left of the initial point. The square roots in the
other witnesses have positive arguments and the ODEs are regular there.

### A singular initial condition (row 10344)

For `x*y' - x + y = 0` with `y(0)=5`, pinned SymPy 1.14.0 and Bela
both return `y=x/2`. The returned family fails the initial datum, and
no differentiable solution on a neighborhood of zero can meet it:
the original equation at zero directly implies `y(0)=0`. Unlike a
calculation in the divided equation, this witness retains the original
coefficient at its singular point.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
f = s.Function("y")
y = f(x)
ode = x*y.diff(x) - x + y
answer = s.dsolve(ode, y, ics={f(0): 5})
assert answer == s.Eq(y, x/2)
assert answer.rhs.subs(x, 0) - 5 == -5
```

Rows 14023 and 14093 repeat 5283 and 8723 respectively, with the same
pinned and compatibility answers and the same nonzero witnesses.

### More initial data and principal-root cases (15551 and 15597)

Both measured outputs match pinned SymPy 1.14.0 exactly.

- **15551**: `x**2*y'' - 4*x*y' + 6*y = 0` with `y(0)=2, y'(2)=-1`.
  The returned `x**2*(C2*x-3*C2-1/4)` has value zero at zero for every
  `C2`. The original equation evaluated at zero also requires `y(0)=0`
  for a twice-differentiable solution there.
- **15597**: `y'+x/2-sqrt(x**2+4*y)/2=0` with `y(6)=-9`.
  The returned `9-3*x` satisfies the data at the branch junction,
  but at `x=5` the radicand is 1 and the original residual is −1.
  The regular open interval immediately to the left therefore cannot
  belong to the unrestricted returned curve.

Rows 16323 and 16354 match pinned SymPy 1.14.0:

- **16323:** `y'-2*sqrt(2*x+y-3)=0`. The returned
  `-2*x+(1+W(C1*exp(-x-1)))**2+3` specializes at `x=C1=0` to
  `y=4, y'=-2`; the expected slope is +2 and the residual is −4.
- **16354:** `x*y*y'-sqrt(x**4+x**2*y**2)-y**2=0`. For the positive
  branch, on the real chart substitute `y=x*sqrt((C1-log(x))**2-1)`.
  With `x=1, C1=5/4`, the radicand is `9/16`, and the original
  residual is `-5/2`. In fact the uncancelled root uses
  `abs(C1-log(x))`, not the signed expression used by the trial.

### More inversion witnesses (17058, 17108, 17272, 17277, 17295)

- **17058**, `y'-6*y**(2/3)=0`, `y(1)=0`: both solvers report
  `8*(x-1)**3`; at `x=0` the residual is `24*(1-(-1)**(2/3))`, not zero
  for the principal power. This repeats the left-chart defect of 8675.
- **17108**, `x*sin(x**2)-cos(sqrt(y))*y'/sqrt(y)=0`: take the direct
  arcsine-squared branch at `x=sqrt(pi/2)` and `C1=1/2` in Bela or
  `C1=-1/2` in pinned SymPy. The branches differ (the cosine term has
  opposite signs) but both have `y=pi**2/36`, `y'=-pi*x/(3*sqrt(3))`,
  and residual `2*x`. The point does not lie on a branch cut or pole.
- **17272**, `y'-2*y-cos(x)/sqrt(y)=0`: use the plus-imaginary branch
  with `x=0` and `C1=29` in Bela or `C1=29/20` in pinned SymPy.
  The two printed families use differently scaled constants and branch
  order, but at these choices both have `y=exp(2*pi*I/3)` and `y'=3*y`.
  Since the principal `1/sqrt(y)=-y`, the residual is `2*y`.
- **17277**, `y'-y/x-x**2*y**(3/2)=0`: both return
  `49*x/(49*C1**2-14*C1*x**(7/2)+x**7)`. At `x=1,C1=0`, `y=49`,
  `y'=-294`, and the residual is −686.
- **17295**, `(-x-3*sqrt(x*y))*y'+y=0`: both report branches
  `exp(C1+2*W(±sqrt(x)*exp(-C1/2)/3))`. In the minus branch,
  take `x=1, C1=-2*log(3/(2*sqrt(E)))`; then the principal `W=-1/2`,
  `y=4/9` and `y'=-4/9`, giving residual `16/9`.

For **18117**, `y'''-sqrt(1-y''**2)=0`, both dialect solvers return
`C1+C2*x-sin(C3+x)`. At `x=pi,C3=0`, `y''=0` and `y'''=-1`, so the
original residual is −2. Squaring the third derivative lost the sign.

- **18575:** The IVP `y'+x/2-sqrt(x**2+4*y)/2=0`, `y(2)=-1`,
  returns `1-x` in both solvers. At `x=1` the radicand is 1 and exact
  substitution gives −1, although the datum at the chart junction holds.
- **18628:** Both solvers return `±27*(1/(x*(C1*x+4)))**(3/2)` for
  `3*x*y'+9*y-2*x*y**(5/3)=0`. Use the minus branch with `C1=0, x=1`:
  `y=-27/8`, `y'=81/16`, and the residual is
  `-243*(1+exp(5*pi*I/3))/16`, not zero on the principal power branch.

For **19150**, `y'+x+sqrt(x**2+2*y)=0`, both dialect solvers return
`C1*(C1+2*x)/2`. At `x=0, C1=1`, `y=1/2`, `y'=1`; the principal root
is 1 and the original residual is 2. The claimed family omits the
sign restriction on `x+C1`.

- **19950 and 20296** repeat 7943, with the same pinned candidate and
  residual at `x=pi/4, C1=0`.
- **20026:** Both dialect solvers return the upper and lower circular
  arcs for `y'/sqrt(1+y'**2)+x-a=0`. Specialize the first (lower) arc
  at `a=C1=0` to `-sqrt(1-x**2)`. At `x=3/5`, its slope is `3/4`,
  and the signed ODE residual is `6/5`.

- **20444 and 20446** repeat the witnesses of 20026 and 6898,
  respectively, with identical pinned and measured branches.
- **20419:** `y-x-a*atan(y')=0`. Set `a=1` and write `q=tan(x-y)`.
  The identical pinned and measured implicit potential is
  `(x+y)/2-log(1+q)/2+log(1+q**2)/4+C1=0`. At `x=0, y=-5*pi/4`
  we have `q=1`; choose `C1=5*pi/8+log(2)/4` so the curve passes
  through the point. The two partials are `1/2` and `1/2`, giving
  `y'=-1`. The original residual is `-pi`, because the principal
  `atan(-1)=-pi/4`, not `-5*pi/4`.

For **21752**, the two solvers return the same candidate for
`y'+sqrt(1-y**2)=0, x'-x-2*y=0`. Its first component is `y=-sin(C2+t)`.
At `t=pi, C2=0`, `y=0` and `y'=1`, so the first original residual is 2
regardless of the second component. The second component is defined
and differentiable there (the inverse-sine argument is zero).

- **22421:** For `y'-(1+sqrt(x-y))/(1-sqrt(x-y))=0`, the
  identical plus-root branch is `-C1-x+2*sqrt(C1+2*x+1)-2`.
  At `C1=8, x=0`, it has `y=-4` and `y'=-1/3` but the principal
  root is 2. The original residual is `8/3` at this regular point.
- **22523:** For `y-x*y'-sqrt(y'**2)=0`, both solvers return the
  unguarded `C1*(x-1)` and `C1*(x+1)`. The first with `C1=1` gives
  residual −2 at `x=0` since the principal root of 1 is 1.

Rows **22978, 22979, and 23140** repeat the singular-data defect of
10344. For `x*y'+y-b=0`, the prescribed values of `y(0)` are 1, 2,
and 1, while `b` is 0, 1, and 3 respectively. Both solvers return
`y=b` in each case. The exact initial-value residuals are −1, −1,
and 2; the undivided equation at zero requires `y(0)=b`.

For **24355**, both engines return the same Piecewise family for
`x*y'-x**k*y**n-y=0`. Set `k=0, n=5/3, C1=0` and use the positive
real `x` chart. The active branch is `(-1)**(-3/2)=I`, constant in
`x` with a nonzero base. At `x=1` the principal `I**(5/3)` is
`exp(5*pi*I/6)`, giving residual `sqrt(3)/2-3*I/2`. No singularity of
the original ODE or of the constant trial is involved.

### Derivative radical chart (6821)

For `(1-y''')*sqrt(1+(y'')**2)-y''*y'''=0`, pinned SymPy 1.14.0
returns an unrestricted family containing `log(x+C2)`. Set `C1=C3=0`,
`C2=-2` and take `x=0`. The differentiated return has `y''=-3/4`,
`y'''=5/8`. The original principal square root is `5/4`, giving
residual `15/16`. This is an interior point of the real-coordinate
chart; the imaginary part of the logarithm is constant there.
The inversion uses `t=y''+sqrt(1+(y'')**2)` and requires
`(t+1/t)/2` to have the principal square-root orientation. The
pinned reference and the corrected chart are both checked in
`tests/py/solvers/ode/test_signed_derivative_radical.py`.

### Complex Bernoulli sibling (6981)

For `(1-x**3)*y' - (2*x+2)*y - y**(5/2) = 0`, pinned SymPy
1.14.0 returns three inverse-power siblings. In the second branch at
`C1=1`, write `y=A*R**(2/3)`, with
`A=2**(1/3)*(-1-sqrt(3)*I)` and
`R=(x**2+x+1)/(4*x**2-8*x+1)`. At zero, `R=1`, `R'=9`, and `R`
stays positive locally. Thus `y=A` and `y'=6*A`. The principal argument
of `A` is `-2*pi/3`, so `A**(3/2)=-4`. The original ODE residual is
`8*A`, not zero.

Regenerate the pinned return with `just cas-ode --only 6981 --engine sympy
--jobs 1 --timeout 180 --verify-timeout 8`; the input digest is
`6687c67fa833b7fa98f185bbc7b1a85e1ab9e623afc23b56a707599da213c47d`.
The exact specialization is in `test_bernoulli_principal_potential.py`.
Retaining `y**(-3/2)` as the transformed chart avoids this inverse-power
ambiguity; the zero solution is evaluated separately in the original ODE.
