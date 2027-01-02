# How sympy-Bela differs from SymPy

Bela offers the API of SymPy 1.14, and code written for SymPy should run
unchanged. Its answers are not always the same. Where SymPy's answer is wrong
or incomplete, Bela aims for the right one, and where Bela finds a shorter or
more general result it may return that. This page summarizes the differences,
and why they exist. For a case-by-case reference, see the
[evidence index](known-differences-index.md). The
[list of bugs in SymPy](sympy-bugs.md) has a short input for each.

## Switching

```python
import sympy_bela.auto  # before anything imports SymPy
import sympy
```

The alias reports its version as `1.14.0+bela` and never falls back to the
real SymPy. To use Bela only in one module, use
`import sympy_bela.sympy as sympy` instead. Do not mix objects from the two
engines. Bela supports CPython 3.11 and newer.

## How close it is

- The SymPy 1.14.0 function-suite inventory had 739 entries absent from the
  passing guard. This is not a failure count: 469 were decorated (including
  expected failures, skips and slow tests), and 256 were optional,
  explicitly skipped or excluded infrastructure. Of the 14 eligible for a
  paired probe, **four** passed upstream in under a second and reproducibly
  failed under Bela. The other ten were not confirmed fast failures.
  The suite also tracks 4,404 passing doctests.
- The test suites of eight projects built on SymPy (51,345 tests) give
  unchanged results.
- Every guarded test is re-run on each change, so a passing test stays passing.

## Kinds of difference

**1. Fixes SymPy has already made.** About 100 corrections from SymPy's
development branch, made after the 1.14 release, are included early. You get
the answer the next SymPy release is expected to give.

**2. Differences supported by independent checks.** A derivative or
substitution can establish whether a candidate matches an integrand or
satisfies an equation. When these checks justify a difference, the
[evidence index](known-differences-index.md) records the inputs, results,
and the conditions under which they differ.

**3. Different methods, different forms.** `integrate` tries a large collection
of integration rules (Rubi) before SymPy's own methods, and checks an answer
from the rules by differentiating it. It solves many integrals that SymPy
leaves alone, and a result can look different from SymPy's or differ by a
constant. Compare such results by their difference or their derivative, not by
their text.

**4. Implementation details that rarely matter.**
- **Deterministic results.** A few SymPy algorithms give different answers
  depending on `PYTHONHASHSEED`; Bela gives one deterministic answer.
- **Object identity.** Equal expressions compare equal, but `a is b` may differ
  from SymPy, which depends on its cache state. Compare with `==`.
- **Symbol names are immutable.** Renaming a `Symbol` after creation raises
  `AttributeError`; in SymPy it can silently corrupt dictionaries and sets.
- **Error messages** can name Bela classes, and some internal orderings (for
  example sparse matrix storage) differ where SymPy does not promise an order.
- **User `Expr` subclasses** without `is_commutative` are treated as
  commutative in `Mul`, where SymPy treats them as noncommutative.

**5. Numeric range limits.** Bela's arbitrary-precision floats keep the binary
exponent in a 64-bit integer. Results beyond about `exp(2**62)` stay
unevaluated instead of becoming astronomically large floats, and a few
assumptions SymPy decides numerically there answer `None`.

**5. Not finished yet.** The four confirmed fast failures above are in
`core`, `matrices` and `printing`. This is a scoped measurement, not a claim
that the rest of the upstream suite passes. `sympy.testing` (SymPy's own test
runner) is not provided.

**6. Mathematica parsing.** `parse_mathematica` follows the Wolfram Language
grammar more closely than SymPy's parser (operator precedence, Unicode names,
`Rule` spellings and others); see the "Mathematica" entries in
[evidence index](known-differences-index.md).

**7. `simplify` tries more.** After SymPy's steps, `simplify` also factors
polynomials, also inside of roots and other functions, rationalizes and denests
numbers such as `1/(sqrt(2) + sqrt(3))` and `sqrt(5 + 2*sqrt(6))`, and
recognizes numbers that are exactly zero. A step is taken only if the result is
shorter by the measure in use, so `x**2 + 2*x + 1` gives `(x + 1)**2`, and
`x**5 - 1` stays. Very large expressions are left as SymPy has them. Other
functions that simplify inside, such as `solve` and `integrate`, are unchanged.

## What Bela adds without changing SymPy behavior

Extra options on SymPy operations use `bela=`. For example,
`simplify(expr, bela={"effort": "max"})` looks for the shortest form with every
method there is, and
`solve(expr, x, bela={"conditions": True})` attaches the input's definedness
premises to the ordinary result. Calls without `bela=` do not opt in.

With `{"effort": "max"}`, `simplify` applies every simplifying function to the
expression, to its parts, and to each other's results, and also searches with
rules that are proved. It returns the shortest form found, never a longer one than
plain `simplify`. No step needs assumptions that the symbols don't have. As in plain
`simplify`, common factors cancel: `x**2/x` is `x`, also at 0. It often takes
more than ten times as long, but the work has a limit, and that limit doesn't
depend on the speed of your computer. You can pass your own `measure` with it, but
no other option. The older `{"full_simplify": True}` means the same.

```python
from sympy import cos, simplify, sin, symbols

x = symbols("x")
simplify((2*x + 3)/(x**2 + 3*x + 2))
# (2*x + 3)/((x + 1)*(x + 2))
simplify((2*x + 3)/(x**2 + 3*x + 2), bela={"effort": "max"})
# 1/(x + 2) + 1/(x + 1)
simplify(sin(x)**4 - 2*sin(x)**2*cos(x)**2 + cos(x)**4, bela={"effort": "max"})
# cos(2*x)**2
```

`integrate(f, x, bela={"effort": "max"})` is for an integral that plain `integrate`
returns unevaluated. It runs the same methods once more and lets each do up to 30
times as much work, less where that could take too much memory. An answer has to pass
the same checks. It states the conditions that it needs, which can be fewer than with
the plain call, because more work can prove more of them. Where plain `integrate` has
an answer without any integral left in it, you get that one. An answer with an integral
left, such as one for the other case of a condition, can be replaced by one with fewer.
It works for definite integrals, with the options of `integrate`, and for
`Integral(f, x).doit(bela={"effort": "max"})`, too. It can take minutes, and most
integrals that stay unevaluated have no closed form at all, so try the plain call
first. You can interrupt it with Ctrl+C.

```python
from sympy import Rational, integrate, sqrt, symbols

c, e, x = symbols("c e x")
f = sqrt(e*x)/((x + c)*(x**2 + 1)**Rational(3, 2))
integrate(f, x)                            # returned unevaluated
integrate(f, x, bela={"effort": "max"})    # solved, with elliptic integrals
```

What the second attempt finds out is remembered like other intermediate results, so a
plain call later in the same session can find an answer that it doesn't find alone.
The answer is checked in the same way.

Where no method finds an indefinite integral, not even one with special functions,
`integrate` tries to prove that no elementary antiderivative exists. With a proof it
returns a `NonElementaryIntegral`, which SymPy only does for `risch=True`. It is a
subclass of `Integral`, prints like one, and has the same methods:

```python
from sympy import Integral, exp, integrate, symbols
from sympy.integrals.risch import NonElementaryIntegral

a, x = symbols("a x")
f = exp(a*x**2 + exp(x))
result = integrate(f, x)                    # Integral(exp(a*x**2 + exp(x)), x)
result.is_elementary                        # False: there is a proof
isinstance(result, NonElementaryIntegral)   # True
result == Integral(f, x)                    # True
type(result.subs(a, 0))                     # Integral: no claim for a special value
```

- The proof is for general values of the parameters. For special ones there can be an
  elementary antiderivative.
- A plain `Integral` says nothing: the attempt does a limited amount of work, and some
  proofs are out of its reach. `bela={"effort": "max"}` allows more.
- Where the answer is a sum of several integrals, each one is tried once more by itself,
  and then each one that is left can have the claim.
- In Bela a `NonElementaryIntegral` is equal to the `Integral` with the same arguments,
  and has the same hash. In SymPy the two differ. `is_elementary` tells them apart.
- `is_elementary` is an attribute of integrals that SymPy doesn't have: `False` with such
  a proof, and `None` where nothing is known, as for every definite integral. It is no
  assumption, and doesn't start a computation. A `NonElementaryIntegral` that you make
  yourself has `False` too: nothing checks that claim.
- Whatever changes the integral loses the claim, except for a new name of a symbol.
  SymPy keeps it for any substitution, also where it is false then.

`owens_t(h, a)` is Owen's T function,
`Integral(exp(-h**2*(1 + t**2)/2)/(1 + t**2), (t, 0, a))/(2*pi)`, with the name and the
arguments of `scipy.special.owens_t`. It is a wedge of the two-dimensional normal
distribution: for `h >= 0` and `a > 0` the probability that `x > h` and `0 < y < a*x`.
`integrate` uses it for `exp`, `sin`, `cos`, `sinh`, and `cosh` of a quadratic over a linear
factor, and for `exp` of a quadratic times `erf`, `erfc`, or `erfi` of a linear term. Except
in special cases, these have no elementary antiderivative.

```python
from sympy import erf, exp, integrate, symbols
from sympy_bela import owens_t

a, x = symbols("a x")
owens_t(1, 2).evalf()               # 0.0784681869930841
owens_t(x, a).diff(a)               # exp(-x**2*(a**2 + 1)/2)/(2*pi*(a**2 + 1))
integrate(exp(x**2)/(x + 1), x)     # has Ei and owens_t
```

SymPy has no such function, so `from sympy import *` doesn't bring it. `sympify` and
`parse_expr` do know the name, and read a printed answer back. For a complex `a`, the
function has the branch cuts of `atan(a)`, and the same side on them.

On these cuts, an antiderivative with `owens_t` can jump by a constant, as one with `log` or
`atan` can: that of `exp(x**2)/(x + 1)` has another imaginary part for `x > 1` than for
`x < 1`. So don't subtract its values at two points, but ask for the definite integral:
`integrate(exp(x**2)/(x + 1), (x, 0, 2))` counts the jumps, and is checked numerically.

`F.jacobian(X, bela={"minimize": "operations"})` and
`hessian(f, X, bela={"minimize": "operations"})` are for matrices that you are
going to evaluate. They build the matrix in two ways and return the one that
needs fewer operations once `cse` has taken out the common parts. Both forms
are mathematically equal. Run `cse` on the result: written out in full, the
matrix can be longer than the ordinary one.

```python
from sympy import Matrix, acos, atan2, cse, sqrt, symbols

x, y, z = symbols("x y z")
r = sqrt(x**2 + y**2 + z**2)
F = Matrix([r, acos(z / r), atan2(y, x)])
J = F.jacobian([x, y, z], bela={"minimize": "operations"})
replacements, (reduced,) = cse(J)
```

`lambdify(args, expr, modules="bela")` makes a function that runs on Bela's own
evaluator. See [Fast numeric functions](user/numeric-functions.md).

`sympy.integrals.transforms` also has the unilateral z-transform, which SymPy
lacks. `z_transform(f, n, z)` returns `(F, R, cond)` for the sum of
`f(n)*z**(-n)` over `n >= 0`, which converges for `abs(z) > R`, and
`noconds=True` returns `F` alone. `inverse_z_transform(F, z, n)` returns the
sequence for `n >= 0`:

```python
from sympy import symbols
from sympy.integrals.transforms import inverse_z_transform, z_transform

n, z, a = symbols("n z a")
z_transform(a**n, n, z)  # (z/(-a + z), Abs(a), True)
inverse_z_transform(z / (z - 1) ** 2, z, n)  # n
```

## Exact comparisons and domain information

- `Min` and `Max` compare a binary `Float` and an exact rational by their
  represented values. `Float(0.1)` is slightly larger than `Rational(1, 10)`.
- An integer or rational symbol can be zero. `atan(k)` stays undecided about
  zero and irrationality until the relevant information about `k` is known;
  `atan(Abs(k))` is nonnegative but not necessarily positive.
- `Abs(0**r)` retains the magnitude until the exponent is known. Substituting
  `r = -1/2` gives `oo` because the magnitude of complex infinity is infinite.
- Plain-text inequalities display in increasing direction (`x > 0` prints as
  `0 < x`). Use `srepr` when the original relational class must round-trip.
