# `evalf` loses digits at poles and in small complex components

SymPy 1.14.0, tested with exact inputs (no low-precision Float argument):

```python
from sympy import I, Rational as Q, atan, erf, loggamma, polylog
print(atan(-Q(15, 8) + I/10**17).evalf(15))
print(loggamma(-5 + Q(1, 10**18)).evalf(15))
print(erf(96 + I/7).evalf(15))
print(polylog(Q(7, 3), -Q(9, 4) + I/10**45).evalf(15))
```

- `atan`: the reference imaginary component is `2.2141441241227411e-18`;
  Arb encloses it in `[2.214532871972318e-18 +/- 3.40e-34]`.
- `loggamma`: the reference real component is `36.108191910254725`;
  Arb encloses it in `[36.65903993111078 +/- 3.69e-15]` with the same sheet.
  Rounding the argument before subtracting the nearby pole loses relative
  accuracy in the pole distance.
- `erf`: the reference imaginary component is about `4.95e-24`; using
  the independent Arb `1-erfc(z)` representation encloses it in
  `[1.561898318521301e-4005 +/- 3.24e-4021]`.
- `polylog`: the reference imaginary component is about `-1.08e-19`;
  Arb encloses it in `[5.876807216685778e-46 +/- 1.92e-62]`.

Each counterexample compares the **exact dyadic** returned by `evalf` to a
ball computed from the exact input. The reference error exceeds half a
unit in the requested final decimal place, even allowing binary rounding.
The same pattern affects several other functions. The descriptors and
independent recipes are in `just/fuzzing/numeric_hunt/`.

Related pinned-reference defects already described in
[known differences](../differences-from-sympy.md):
`log(1 + Q(1, 10**50)).evalf(30)` returns zero although `log1p` has a
strictly positive ball; the exponential generating function with the
exact dyadic input `Float(1.9)` is approximately `6.685894442279269`,
not `2.7182818284590451`.

## Reference-only example: complete elliptic integral of the third kind

For `elliptic_pi(Q(2,7), Q(19,17) + 3*I/11).evalf(30)`, SymPy
1.14.0 returns real component `2.40890111308212700940162245506857`.
Arb's complete third-kind integral encloses that component in
`[2.40890111308212700940162247596648497045417925 +/- 4.26e-47]`.
The error exceeds `2e-26`, more than four orders of magnitude above
half a decimal unit at 30 significant digits. The measured base sympy-Bela
path leaves this input unevaluated. mpmath 1.3.0 reproduces the loss at
103 working bits when called with the arguments converted at 108 bits.

## Small arguments of `polylog` and `lerchphi`

SymPy 1.14.0 (mpmath 1.3.0) loses every digit of `polylog(1, z)` and
`lerchphi(z, 1, 1)` once `|z|` is below the working precision:
`polylog(1, Float('1e-20')).evalf()` returns `6.77626357803440e-21`
(true value `1.00000000000000e-20`), `lerchphi(Float('1e-20'), 1, 1).evalf()`
returns `0.999895924454100` (true value `1 + 5e-21`) and
`lerchphi(Float('1e-293'), 1, 1).evalf()` returns `0` (true value `1`).
mpmath evaluates `Li_1(z)` as `-log(1 - z)` with `1 - z` rounded to the
working precision first, so `Li_1(1e-20)` becomes `2**-67`; `lerchphi`
with `a = 1` divides that by `z`.

Two neighbours fail the same way. For `a != 1`, mpmath's integral
representation of `lerchphi` cancels for small `|z|`: at 53 bits
`mpmath.lerchphi(mpf('-1e-20'), 1, 2)` is `0.500000005239916 -
2.58e-8j`, with a spurious imaginary part, where the defining series
`sum(z**k/(k + a))` gives `0.5 - 3.3e-21`; positive `z` loses digits from
about `1e-20`, negative `z` from about `1e-7`. And the polylogarithm series
stops at an absolute tolerance, so for very negative orders it drops the
second term: `mpmath.polylog(-60, mpf('1e-20'))` is `1.0e-20`, where
`z + 2**60*z**2 + ...` is `1.0115e-20`.

Bela deliberately does not reproduce these in any dialect, native or C:
the shared evaluator rounds `1 - z` with as many extra bits as `z` is small
(and uses `z + z**2/2` below the working precision), and for `|z| < 2**-8`
sums the defining series with a relative stopping rule. The verified ball
evaluator also stops its polylogarithm series relative to `|z|` instead of
at an absolute `2**-p`, so tiny arguments certify at modest precision.
Property tests against the defining series are in
`tests/py/core/evalf/test_evalf_accuracy.py` (tracker T0384).

## Large arguments and a zero of `Ci`

```python
from sympy import Ci, Rational, besselj

q = Rational(10**30, 7)
print(besselj(0, q).evalf())                           # -8.02948404024912e-16
print(Ci(q).evalf())                                  # -6.46041251420535e-30
print(Ci(Rational('0.61650548562071623378')).evalf())   # 4.25203922076758e-20
```

In SymPy 1.14.0 all three signs are wrong. At the exact arguments, mpmath
at 120 and 200 decimal digits gives `1.772811617175290423925e-15`,
`6.844007906291871524335e-30`, and `-2.264447938313325068592e-20`.
For the large arguments, rounding before reducing the oscillatory phase
can move the phase across a zero. For the last argument it moves the
point across a zero of `Ci` itself. Bela accounts for the argument's
conditioning before taking digits or deciding a branch; the reference
values are stored in `tests/py/core/evalf/test_evalf_function_accuracy.py`.


## A wide exponent is not a license for unbounded reduction

`cosh(exp(Float('1e20')))` and `sinh(-exp(Float('1e20')))` have finite
mathematical values. But reducing the outer exponential against `log(2)`
naïvely needs on the order of `10**20 / log(2)` bits of the reduction
constant (the magnitude of the *inner* exponent's binary exponent).
SymPy's eager computation raises `OverflowError`. Bela keeps the outer
function symbolic beyond its existing work budget; it does not turn the
finite value into `oo` or pretend it has a Float payload.

## A comparison that needs more than a hundred digits

```python
from sympy import S, cos, sin

one = cos(2)**2 + sin(2)**2
print(one - 1/S(10**120) < 1)
```

SymPy leaves this unevaluated: the digits that `evalf` takes don't show the
difference, and its test `test_round` expects that. Bela encloses both sides
at rising precision and returns `True`, and `False` for `one + 1/S(10**120) < 1`.
Where the enclosures don't separate within the limit of bits, as with
`10**2000`, or for `one < 1`, the comparison stays unevaluated.

## A floor just below an integer

```python
from sympy import exp, floor, log

print(floor(log(8)/log(2) - exp(-1000), evaluate=False).evalf())
```

SymPy prints 3, and its test `test_evalf_integer_parts` expects that. The
number is `3 - 5.1e-435`, so its floor is 2. Bela follows such a difference
until its sign shows, up to 4,096 bits.
