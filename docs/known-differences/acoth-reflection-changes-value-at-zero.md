# Eager acoth reflection changes its value at zero

In pinned SymPy 1.14.0, constructing `acoth(y - x)` can extract a minus
sign before it is known that `y - x` is nonzero. This is the zero-value
issue covered by upstream PR #30590, here reproduced with a two-symbol
argument from the historical fuzzer:

```python
from sympy import S, acoth, symbols

x, y = symbols('x y')
f = acoth(y - x)  # -acoth(x - y)
assert f.xreplace({x: S.Zero, y: S.Zero}) == -acoth(0)
```

The argument at this point is exactly zero, and the specified value of
`acoth(0)` is `I*pi/2`. The reflected expression gives `-I*pi/2`,
a discrepancy of `-I*pi`. The simultaneous replacement avoids an
intermediate rewrite with only one variable specialized.

The seed-877 replay of legacy finding `1794752203:220` and its decimal
mutation refutes the reference on this same point. Both sympy-Bela interfaces
retain the unreflected expression and pass the structural oracle. The
checker compares against an inert `acoth` node so the input cannot be
rewritten by the same eager constructor it is testing.

The inert replay descriptor is `tests/py/fuzz/acoth_zero_hunt4.json`.

The same eager rewrite survives `together(acoth(-x/(r + 1/2)))`:
`x = r = 0` is away from the denominator pole and gives the same
`-I*pi` discrepancy. It also survives cancellation in the historical
quotient with numerator `acoth(-z)` and denominator
`polygamma(k/p + p, x + n)`. At `z = k = 0`, `p = 1`, `x = 2`,
and `n = -1`, the denominator is exactly `polygamma(1, 1) = pi**2/6`,
so the discrepancy is `-6*I/pi`. The literal variants preserve nonzero
denominators at their respective recorded witnesses.

The companion circular `acot` rewrite has the same problem in pinned
1.14.0: `acot(-y)` is constructed as `-acot(y)`, giving `-pi/2` at
`y = 0` instead of `pi/2`. Historical `cancel` case `1794863088:106`
multiplies this term by a factor that specializes to exactly `75` at
`x = y = z = 0, p = 1`; its literal mutation gives `100`. The reference
discrepancies are `-75*pi` and `-100*pi`, respectively. Both Bela
interfaces retain the original sign-sensitive node in both cases.

Two `apart` cases preserve the same wrong reflection. For
`acoth(-p + r*z)`, choose `p = r = z = 1` to expose `-I*pi` error.
For `x*o*z**w/acoth(-1 - w)`, choose `w = -1`, `x = o = z = 1`.
The true denominator is `I*pi/2`, not `-I*pi/2`; the reciprocal
therefore has error `4*I/pi`. Both Bela outputs were certified.

In the `trigsimp` backlog this also changes a positive real power.
For `Float('3.14159')**(acot(-y)*tan(3*z/4))`, take `y = 0` and
`z = pi/3`. The exponent must be `pi/2`, not `-pi/2`. The base is
strictly greater than one, so these two powers are unequal. The
literal tangent-coefficient mutation has the same witness with `z = pi/5`.

In `powsimp`, the reciprocal `1/acoth(-z)` has error `4*I/pi` at
`z = 0`. A polynomial argument, `acot(-x**2*(2*y + 2/3)/2)`,
also has the wrong sign at `x = y = 0`; changing `2/3` to `1`
preserves the witness.

Factoring does not repair the reflection. In the historical `factor`
case with argument `(I - x)*r`, use `x = r = 0`. In
`acoth(-7*c) + besseli(3, z) - pi - 2/3`, use `c = z = 0`; the
common offset is finite and unchanged, and the discrepancy is `-I*pi`.
Replacing `-7` by `-6` preserves the same witness.

The seed-877 `simplify` replay also refuted circular `acot` reflections
in three contexts. For `sqrt(k**(-1/2))*acot(-c)`, take `k=1, c=0`;
for `acot(-y*x/Abs(k))`, take `x=k=1, y=0`. Both returned values are
smaller than the correct value by `pi`. For a sum containing
`-acot(EulerGamma-z)`, choose `z=EulerGamma`; the common offset is finite
at `x=y=0, k=1`, and the returned sum is larger than the correct one by
`pi`. Both Bela interfaces passed the exact checks.

Two further `simplify` witnesses are `tan(acoth(y-p))` at `y=p=1`,
where the erroneous value is `-I*tanh(pi/2)` instead of `I*tanh(pi/2)`,
and `acot(-x**Rational(-5, 6))` at `x=oo`, where the reflected result
is `-pi/2` instead of `pi/2`. The latter requires unrestricted `x`:
no finite nonzero `x` makes the negative fractional power zero.

Integration can preserve the same wrong sign: for `integrate(acot(k/I + z), x)`
with integer `k`, set `k=z=0`. The correct derivative is `pi/2`, while the
reflected primitive differentiates to `-pi/2`. Seed 877 refuted pinned
SymPy and certified both Bela primitives on the raw input.

The sign error also survives numeric evaluation with free symbols.
For real `r`, pinned SymPy rewrites
`acoth(tan(-Float('0.5')*r)).evalf(50)` to `-acoth(tan(0.5*r))`.
At `r=0` this differs from the original value by `-I*pi`. Likewise,
`N(legendre(x/100, 6) + acot(-2*Float('3.14159')*z), 5)` has the
wrong sign of the inverse cotangent at `z=0`, changing the value
by `-pi`. The common Legendre term is finite at `x=100`.

For even `e`, `acoth(I*e).evalf(5)` on pinned SymPy returns
`-I*acot(e)`, also wrong at the admissible value `e=0`.
For positive `p`, the expression
`(-acot(Mod(-7-x, z-p))).evalf(15)` becomes `acot(Mod(x+7, p-z))`.
At `x=-7, z=0, p=1`, the remainder is zero with a nonzero modulus,
and the returned value is `pi/2` instead of `-pi/2`.

The sign error remains visible even inside a positive-base power:
`(5**(3*acoth(-r**2))).evalf(5)` for real `r`. At `r=0`, the ratio of
returned to expected values is `exp(-3*I*pi*log(5))`, not `1`: the bounds
`4/3 < log(5) < 2` put `3*log(5)` strictly between successive even integers.

When the inverse cotangent is independent of the limit variable, the same
construction error remains. For example, `limit(acoth((7/3 - k)*z), x, oo)`
for a fixed integer `k > 3` must retain the constant principal value at
`z=0`. The historical replay uses exact `Rational(7, 3)` and two large
consecutive integers `k`, not a floating approximation.

The same rewrite survives expansion inside a ceiling. In pinned SymPy,
`ceiling(acot((pi-r)/(2*r+z))).expand()` contains the reflected
cotangent. At `r=pi, z=0` the denominator is nonzero: the returned
ceiling is `-1`, whereas the original ceiling of `pi/2` is `2`.
The raw seed-877 replay also refutes five expanded bare inverse
cotangents at regular zeros; both Bela interfaces pass all six checks.

Composition with sine also preserves the sign error. The seed-877
expansion of `sin(acoth(pi-x)) * (-2)**(x+1+w)/(-2*x)**2` has a
finite nonzero common factor at `x=pi, w=1`. The sine factors there
are `I*sinh(pi/2)` and `-I*sinh(pi/2)`, respectively. The same
witness works for the mutation replacing the denominator exponent by
zero. Both Bela interfaces preserved the unreflected value.

The order-two series of `acot(Float('2.0e+10', 30)*y/(x-2))` about
`x=1` also carries the sign error in pinned SymPy. At `y=0` the
argument vanishes on a whole neighborhood of `1`; the constant term
must be `pi/2`, not the returned `-pi/2`. This witness does not certify
the competing symbolic series for all complex values of `y`.

The seed-877 replay also certifies 13 `subs` and `xreplace` inputs on
both Bela interfaces and refutes the pinned reference on each. For
example, apply `subs(x, z-x)` to the lower-left entry `acoth(x)` in
`Matrix([[1, 0], [acoth(x), 2]])`. At `x=z=0`, the reflected reference
entry is `-I*pi/2`, not `I*pi/2`. In the real positive-base example,
`(p**acoth(3/4-x)).subs(p, Float('0.5'))` at `x=3/4` differs by the
factor `exp(I*pi*log(2))`, which is not 1 since `0 < log(2) < 1`.
Here `3/4` denotes the exact SymPy `Rational(3, 4)`.

Expansion before `collect` also preserves the wrong reflected sign. For
integer `k` and odd `o`, `collect(expand(o*acoth(100-k)), x)` returns the
reflected expression in pinned SymPy. At `k=100, o=1` its value is
`-I*pi/2`, not `I*pi/2`. Two cubic-argument `acot` inputs exhibit the
same defect: the expanded argument of
`acot((4*(Rational(2, 3)-x)*(n+c))**3)` vanishes at `x=2/3, n=-1, c=0`.
Both Bela interfaces passed exact checks for all four seed-877 inputs.

The principal cube root does not hide the sign error either:
`collect(expand(cbrt(acoth(-Rational(3, 2)*z))), x)` has the wrong phase at
`z=0`. The original and reflected radicands are `I*pi/2` and `-I*pi/2`,
so their cube-root phases are `pi/6` and `-pi/6`. Both Bela interfaces
passed this exact replay for scales `3/2` and `5/4`.

The inverse-cotangent sign also changes when the argument vanishes
because a binomial coefficient is zero. In the seed-877 `xreplace`
case `:1728`, the input is `acot(-binomial(sech(c), r + 3/4))`, with
an exact rational shift. The replacement target `y` is absent, so the
operation should preserve the original function. At `c=0, r=5/4`, the
inner coefficient is `binomial(1, 2) = 0`; the expected value is `pi/2`
and pinned SymPy gives `-pi/2`. Both Bela interfaces pass, including
for shift 1 and witness `r=1`. Raw documentation seed:
`tests/py/fuzz/binomial_acot_xreplace.json`.

In historical record `:1172`, substituting `x = sin(-7)` in
`Piecewise((y, 18446744073709551617 + r > -1), (Max(-3, n), True)) - acoth(x*r)`
reflects the `acoth` argument in pinned SymPy. At `r=0, y=1, n=-2`,
the first branch is selected, so the correct value is `1 - I*pi/2`.
SymPy gives `1 + I*pi/2`. The fallback mutation has the same witness.
Both Bela interfaces preserve the unreflected argument. Raw seed:
`tests/py/fuzz/acoth_negative_sine_substitution.json`.

Historical record `:1374` also exposes the same issue with the input
`acoth(x*I**(-2))` and a substitution for an absent symbol. Since
`I**(-2) = -1`, the result must still give `I*pi/2` at `x=0`, not
`-I*pi/2` as in the pinned reference.

A surrounding minimum can retain the wrong sign. Historical record
`:1290` substitutes `x=-5/6` into
`Min(acoth(acot(-7-k)), -z*x-y)`. At `k=-7, z=0, y=-2`, its two
arguments must be `acoth(pi/2)` and 2. The first is positive and less
than 1: its logarithm argument `(pi+2)/(pi-2)` lies between 1 and 5,
and `exp(2)>5`. Pinned SymPy instead returns `-acoth(pi/2)`. Both
Bela interfaces preserve the positive branch. The raw replay is
`tests/py/fuzz/minimum_nested_acot_substitution.json`.

For the seed-877 `collect` case `:1722`, the argument is
`tan(Float('2.0e+10'))*(x + z + 1/2)`. The stored floating coefficient
is finite, and its binary halving is exact, so expansion still gives
exactly zero at `x=-1/2, z=0`. Pinned SymPy reflects the argument and
returns `-I*pi/2` there; both Bela interfaces give `I*pi/2`. The
`3/2` offset mutation is not certified by this argument because its
expanded floating coefficient is rounded.

Two constant-series replays of `acot(-1/(k-y))` for `k=-7,-6`
(`:1584`, seed 877) also distinguish the reflected forms. At `y=oo`
the reciprocal is zero; the complete series is the constant `pi/2`,
not `-pi/2`. Both Bela interfaces retain the original argument.

Record `:183` shows that two nested principal powers can preserve the
inverse-cotangent sign error. Set `c=-2, e=2, x=0`. The correct inner
cotangent is `pi/2`, so the entire result is positive real. The reflected
answer starts from `-pi/2`; for `T=2**exp(2)`, its first power has principal
phase `pi*(T-168)`. Multiplying by the outer exponent
`-2+(j/3)**3-pi/2` gives a phase strictly between `pi` and `2*pi`, as
certified by Arb, for both historical variants `j=0,1`. The reference
result has a negative imaginary part; both Bela outputs pass.

The constructor probe for `erfi(acoth(-x))` also detects the reflection
(seed 883, history record `:439`). Pinned SymPy constructs
`-erfi(acoth(x))`, which at `x=0` is `-I*erf(pi/2)`. The original
composition gives `I*erf(pi/2)`, nonzero because the real integrand
of `erf` is positive. Both Bela interfaces retain the unreflected tree.

Two more constructor witnesses from seed 883 retain the sign error
through an outer function. For `gamma(acoth(-r))`, take `r=0` and
write `a=pi/2`. The correct value `Gamma(i*a)` has negative imaginary
part, while the reflected `Gamma(-i*a)` has positive imaginary part.
Indeed the Weierstrass phase of `Gamma(1+i*a)` is
`-EulerGamma*a + sum(a/n - atan(a/n))`. It lies in `(-a,a)`:
its first summand is less than `a`, the tail is at most `a**3/12`
by integration of `t**2/(1+t**2)` and the integral bound on
`sum(1/n**3, n>=2)`, and `1/4 < EulerGamma < 1` with `a**2/12 < 1/4`.
The sign follows by recurrence and conjugation.

For `atan2(Max(z, y**4-k*q), acot(-k**(1/3)))` and the integer-power
mutation, choose `k=0, y=1, z=0, q=1`. The inputs to `atan2` are
`(1, pi/2)`; the reference instead uses `(1, -pi/2)`. The quadrants
are different. Both Bela interfaces preserve the original trees.

For history record `:723`, the argument is `assoc_legendre(l,1,x/n) -
sin(tan(x))`, with `l=7` or `6`. At `x=pi, n=-pi`, the associated
Legendre factor is zero: its polynomial derivative is finite at `-1`,
and `sqrt(1-(-1)**2)=0`. The tangent term is also zero. Thus the
original `acot` gives `pi/2`; the reflected SymPy tree gives `-pi/2`.
Both Bela interfaces preserve the original constructor tree.

In seed-883 history record `:1028`, substituting `y=2` into a `Piecewise`
expression preserves a guard involving `6**(-m)*acot(-r) < 1/10`.
At `r=m=0` the original guard is false (`pi/2 > 1/10`), but the
reference's reflected guard is true. At `x=1`, the reference returns 1
instead of the negative default value, or instead of 0 in the
zero-numerator mutation. Both Bela interfaces preserve the guard.

The `collect` mutation of history record `:1722` uses `3/2` as the
translation inside the tangent-scaled affine argument. Multiplying the
stored tangent coefficient by `3/2` rounds the intercept, so the exact
zero of the constructed dyadic expression at `z=0` is
`x=-5480419173083278/3653612782055519`, not `-3/2`. The original `acoth`
is `I*pi/2` there; the reflected reference result is `-I*pi/2`.

In `xreplace` replay `:346`, replacing `x` with `1` leaves a rounded
Float intercept `C` and the affine argument `C - e - 2*y`. The `-2`
from the substitution rounds away at the stored precision. At `e=0,
y=C/2` the stored argument is exactly zero. Both Bela interfaces
return an expression that specializes to `pi/2`; SymPy's reflected
expression specializes to `-pi/2`. The exponent mutation has the same
failure. This is a claim about the stored Float argument, not about
the unrounded power. A shorter counterexample with the same mechanism:

```python
from sympy import Float, Symbol, acot, pi

x, y = Symbol('x'), Symbol('y')
c = Float('1e30', 15)
arg = (c - 2*x - 2*y).xreplace({x: 1})
assert arg.xreplace({y: c/2}) == 0
assert acot(arg, evaluate=False).xreplace({y: c/2}) == pi/2
assert acot(c - 2*x - 2*y).xreplace({x: 1}).xreplace({y: c/2}) == pi/2  # fails
```

Replay seed: `tests/py/fuzz/document_seeds/acot-huge-intercept-xreplace.json`.

In `evalf` record `:1254` and its sine-argument mutation, the inverse
cotangent argument is `-5/(4*x*y)`. At `x=r=c=1, y=oo, z=0`, it
is zero and the two prefactors have signs `(-,+)`. The correct value
is `-oo`, whereas SymPy 1.14 returns `oo`, regardless of coefficient
rounding. A shorter reproducer:

```python
from sympy import Symbol, acot, oo

y = Symbol('y')
assert (-y*acot(-1/y)).evalf(2).subs(y, oo) == -oo  # fails: returns oo
```

Both Bela results retain the correct branch. The checker certifies the
10-bit symbolic coefficients with rational rounding cells and alternating
sine bounds; this is not exact equality to the unrounded expression. Replay seed:
`tests/py/fuzz/document_seeds/evalf-acot-infinite-denominator.json`.

The seed-877 mutation audit also refutes the reflected forms under
`trigsimp(acoth(-2*x))`, `factor(acoth(p*(I-x)))`, and
`simplify(tan(acoth(y-c)))`: specialize respectively at `x=0`,
`p=1, x=I`, and `y=c=1`. The constructor cases
`gamma(acoth(-c))` and `erfi(acoth(-2*x))` distinguish the signs as well:
Gamma has opposite nonzero imaginary parts at `±I*pi/2`, and
`erfi(I*pi/2) = I*erf(pi/2)` is nonzero. For `subs` on `acot(-r)`
with an absent substitution symbol, `r=0` still gives `pi/2`, not
`-pi/2`. For `expand(ceiling(acot((pi-n)/(2*n+z))))`, at `n=-1,
z=oo` the argument is zero and the ceilings are 2 and -1. Both Bela
interfaces preserve the correct forms on these replays.
