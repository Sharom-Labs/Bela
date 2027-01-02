# Integrals, products, and solutions in another closed form

An antiderivative is determined up to a constant on every interval, and the
same function has many closed forms. sympy-Bela looks for an antiderivative by
Rubi's rules before SymPy's methods, and evaluates some products and sums that
SymPy 1.14.0 leaves as they are. SymPy's own tests compare with one form.

Each accepted difference was checked in every assertion of its test, not only
the first that differs: the derivative of the answer agrees with the integrand
at real points on both sides of zero, for positive, negative, and integer
parameters, and the parameter values where a formula divides by zero have a
case of their own.

## Where SymPy's form is not right everywhere

- `integrate(sqrt(x**2 + z**2), x)` is
  `x*z*sqrt(x**2/z**2 + 1)/2 + z**2*asinh(x/z)/2` in SymPy. At `x = 1`,
  `z = -2` its derivative is `-sqrt(5)`, but the integrand is `sqrt(5)`. The
  form with `atanh(x/sqrt(x**2 + z**2))` is right for both signs.
- `lowergamma(y + 1, x)`, for `exp(-x)*x**y`, has a pole at `y = -1`;
  `-uppergamma(y + 1, x)` doesn't.
- The answer for `integrate(x**n*exp(-x)*log(x), (x, 0, oo))` with
  `polygamma(0, n) + 1/n` is undefined at `n = 0`, inside its own condition
  `re(n) > -1`. `polygamma(0, n + 1)` has the value `-EulerGamma` there.
- `sqrt(3)*atan(sqrt(3)*tan(x/2))` for `1/(2 - cos(x))` jumps at every odd
  multiple of `pi` and needs a `floor` to make up for it. With
  `sqrt(3)*x/3 + 2*sqrt(3)*atan(sin(x)/(2 + sqrt(3) - cos(x)))/3` the
  antiderivative is continuous on the real line.
- `log(tanh(x/2))` for `csch(x)` is real only for `x > 0`; `-acoth(cosh(x))`
  is real on both sides of zero.

To see the first of these, differentiate the answer at `z = -2`:

```python
from sympy import diff, integrate, sqrt, symbols

x, z = symbols("x z")
answer = integrate(sqrt(x**2 + z**2), x)
diff(answer, x).subs({x: 1, z: -2}).evalf()  # 2.23606797749979
```

## Values that SymPy doesn't find

- The Wallis product `Product(4*i**2/((2*i - 1)*(2*i + 1)), (i, 1, oo))` is
  `pi/2`.
- `exp(x)/(x + 1)**2` has the antiderivative `exp(-1)*Ei(x + 1) - exp(x)/(x + 1)`.
- `exp(x)/(1 + exp(2*x))` has `atan(exp(x))` instead of a `RootSum`.
- `sin(x)*exp(-3*x**2/2)` has an antiderivative with `erf`, also as a part of the
  solution of a differential equation.
- `f'(x) = sqrt(f(x))` with `f(1) = 1` has two candidates for the constant.
  `(x - 3)**2/4` belongs to the negative root at `x = 1`; the solution is
  `(x + 1)**2/4`.
- A product over an empty range is 1, also when another range is infinite. So
  the density of the eigenvalues of a circular ensemble of order 1 is
  `1/(2*pi)`.

## Forms of the same length

Rubi writes one inverse hyperbolic function for a difference of two
logarithms, `cot(x)**2` for `cos(x)**2/sin(x)**2`, and one condition such as
`Ne(n, 0)` for `Ne(n**2, 0)`. Expanded polynomials, partial fractions, and an
exponential multiplied into a sum differ only in their arrangement.

## The selected square-root branch of an ODE

For `sqrt(f'(x)) = x-a`, real solutions of `f' = (x-a)**2`
satisfy the original equation only for `x >= a`. A guarded expression
can return `nan` off its branch; that is not a residual that can be
ordered against a numerical tolerance. Verification tests evaluate
where the branch is defined and separately check the excluded side.

## Integrating an affine function over a tetrahedron

`polytope_integrate` returns a finite result for `x + 1` over the tetrahedron
with intercepts `1.5`, `1.25`, and `2`, where SymPy returns `nan`. The
volume is `(3/2)*(5/4)*2/6 = 5/8`; the centroid has `x = 3/8`. The
mean of an affine function equals its value at the centroid, so the integral
is `(5/8)*(11/8) = 55/64`, up to rounding of the floating result.


## More terms, and other names for constants

- `exp(1 + sqrt(x)).nseries(x, n=3)` has all terms below `x**3`; SymPy stops at
  `O(x**(3/2))`.
- The series of `1/(1 - x - x**2)` at the inverse of the golden ratio is factored
  with other numbers in it, whose values agree.
- The integral of `a` over the part of `(0, z)` below `y` has a case for `z < 0`
  instead of the term `a*Min(0, z)`. Both agree for every order of the parameters.
- The nonlinear system in the documentation of `dsolve` has the solution
  `x = -C1/(C2 - cos(t))`, `y = -1/(C2 - cos(t))`. `C1` can be zero or negative,
  which `exp(C1)` in SymPy's answer leaves out.
