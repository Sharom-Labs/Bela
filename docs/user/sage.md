# Using sympy-Bela in SageMath

Bela supports SageMath since version 0.1.3. You need SageMath itself, with
Python 3.11 or newer, installed in [the usual
way](https://doc.sagemath.org/html/en/installation/index.html). Then install
Bela with SageMath's own `pip`:

```console
sage -pip install "sympy-bela>=0.1.3"
```

This puts Bela among SageMath's packages, or among your own if you can't write
there. Where SageMath allows it, `sage -pip install --user` keeps Bela out of
SageMath's folder in any case.

`uv add sympy-bela` is not enough here: it installs Bela into the Python
environment of your project, and SageMath has its own Python, which doesn't look
there. It is the right command for using Bela without SageMath. Bela doesn't
install SageMath, and doesn't need it otherwise.

The two ways to use it answer different needs:

| | What changes |
| --- | --- |
| `import sympy_bela.auto` | Bela takes the place of SymPy in this session or script: all that SageMath computes with SymPy, it computes with Bela. |
| `algorithm="bela"` | You choose Bela call by call, for the functions that take `algorithm="sympy"`: `integrate`, `limit`, `sum`, `product`, `solve`, `laplace`, `inverse_laplace`, and `simplify`. SymPy stays available for comparison. |

## Bela in place of SymPy

Make this the first line of a session, a notebook, or a script:

```python
import sympy_bela.auto
```

Then `algorithm="sympy"`, `import sympy`, and all that SageMath does with SymPy
by itself, such as `solve_diophantine`, mean Bela:

```python
x, y = var("x, y")
integrate(x^2*exp(-7*x), x, algorithm="sympy")
# -1/343*(49*x^2 + 14*x + 2)*e^(-7*x)
len(solve_diophantine(x^2 - 9*y^2 == 7))
# 4
```

- **Only what SageMath computes with SymPy gets faster.** By default, `limit`,
  `sum`, `product`, `solve`, `laplace`, `inverse_laplace`, and `simplify` use
  Maxima, so they need `algorithm="sympy"` or, after `enable()`,
  `algorithm="bela"`.
- The import has to come before anything uses SymPy. Afterwards it raises
  `ImportError: sympy_bela.auto must be imported before sympy`; then restart
  SageMath.
- To have it in every session, put the line at the top of `~/.sage/init.sage`.
  SageMath reads this file when an interactive session or a notebook starts, but
  not for scripts.
- To use Bela without changing the code, set `BELA_AUTO` before SageMath starts:
  `BELA_AUTO=1 sage`, or `BELA_AUTO=1 sage script.sage`. A notebook that isn't
  started from this shell needs the variable in the settings of its kernel. In
  `kernel.json`, add `"env": {"BELA_AUTO": "1"}`.

Here `algorithm="sympy"` answers in the form that SageMath gives SymPy's results.
For example, `laplace` gives a tuple with the condition of convergence.
`algorithm="bela"` works here, too. For equations with parameters, it is the
better choice: `solve(a*x == b, x, algorithm="sympy")` can return an object
`ConditionSet`, while `algorithm="bela"` gives `[x == b/a]`.

`sympy_bela.sage.algorithm_libraries()` tells which library is behind
each `algorithm=` name:

```python
import sympy_bela.sage
sympy_bela.sage.algorithm_libraries()
# such as {'sympy': 'Bela 0.1.3', 'bela': 'Bela 0.1.3'}
```

Without `sympy_bela.auto` and `BELA_AUTO`, the first is SymPy with its version.

## `algorithm="bela"`

```python
import sympy_bela.sage
sympy_bela.sage.enable()

x, k, s, t = var("x, k, s, t")
integrate(x^2*exp(-7*x), x, algorithm="bela")
# -1/343*(49*x^2 + 14*x + 2)*e^(-7*x)
limit(abs(x - 7)/(x - 7), x=7, algorithm="bela")
# und
sum(1/(k*(k + 4)), k, 1, oo, algorithm="bela")
# 25/48
product(1 + 1/k^2, k, 1, oo, algorithm="bela")
# sinh(pi)/pi
solve(x^2 - 2*x - 15 < 0, x, algorithm="bela")
# [[x > -3, x < 5]]
laplace(t^3*exp(-2*t), t, s, algorithm="bela")
# 6/(s + 2)^4
inverse_laplace(s/(s + 3), s, t, algorithm="bela")
# dirac_delta(t) - 3*e^(-3*t)
simplify(tan(x)*cos(x), algorithm="bela")
# sin(x)
```

`enable()` affects these eight functions, their other names `integral` and
`lim`, and the methods `integrate`, `integral`, `limit`, `sum`, `prod`, and
`solve` of expressions. Use the function `simplify(expr, algorithm="bela")`: the
method `expr.simplify` is compiled and doesn't take it. The methods `laplace` and
`inverse_laplace` take no `algorithm` in SageMath, so use the functions there,
too. Calls without `algorithm="bela"`
give the same results as before. `disable()` takes the algorithm away again,
and `is_enabled()` tells the state.

- **Don't leave out `enable()`.** Without it, SageMath's `solve` ignores the
  unknown name and gives its own answer without a warning. `is_enabled()` makes
  sure.
- `reset()` clears your variables, the assumptions, and the imported names such as
  `sympy_bela` and `to_bela`, but the algorithm stays enabled.
- Many equations are meant in the real numbers. Then add `domain="real"`,
  which also works for systems:

  ```python
  solve(abs(x - 3) == 5, x, domain="real", algorithm="bela")
  # [x == -2, x == 8]
  ```

This is all you need at the `sage` prompt, in a notebook with SageMath's kernel,
and in `.sage` files. In a Python file, which you run with `sage -python`,
import SageMath's functions first, and write powers with `**`:

```python
from sage.all import *
import sympy_bela.sage
sympy_bela.sage.enable()

x = var("x")
print(integrate(x**2*exp(-7*x), x, algorithm="bela"))
```

To have it in every session, put `import sympy_bela.sage` and
`sympy_bela.sage.enable()` into `~/.sage/init.sage`. SageMath reads this file
when an interactive session or a notebook starts, but not for scripts.

### What the answers mean

- What Bela can't compute comes back unevaluated, not as an error, and so does
  a result that SageMath has no way to write.
- An input with a function that has no checked counterpart in Bela gives a
  `ConversionError`, which is a `NotImplementedError`.
- Something else in the place of a variable, such as an `x` that is 5 by now,
  gives a `ValueError`.
- A result that needs a condition is a `cases` expression. It can't be plotted
  or differentiated in SageMath. If you know which case you need, `assume` it
  first.
- **Integrals.** An integral that diverges to infinity is `+Infinity` or
  `-Infinity`. If it diverges in another way, such as `1/x` from -1 to 1, it is
  `NaN`. For a function made with `piecewise`, use its method:
  `f.integrate(x, 0, 7, algorithm="bela")`. The function
  `integrate(f, x, 0, 7)` refuses it, whichever algorithm you name, because
  SageMath tries to evaluate `f` first.
- **Limits.** `und` means that the two one-sided limits exist and differ. `ind`
  means that the function stays bounded without a limit. `Infinity` without a
  sign means that only the absolute value has a limit.
- **Sums and products.** Their variable and an endpoint that is a variable stand
  for integers. The variable goes from the first endpoint in whole steps as long
  as it doesn't pass the last one, so that from 3 to 1 a sum is 0 and a product
  is 1. A formula with a variable endpoint is right only if the last endpoint
  isn't smaller than the first one. Formulas with parameters are the generic ones: they can fail for
  single values, such as those where a factor of the product is 0.
- **Laplace transforms.** The result is the transform alone, without the
  half-plane of `s` where the integral converges. If it needs a condition on a
  parameter, it is a `cases` expression, and unevaluated where the condition
  doesn't hold: `t^a` needs `real_part(a) > -1`. With `assume(a > 0)` first, you
  get the formula alone. A `dirac_delta(t)` counts in full, so that its transform
  is 1.
- **Inverse Laplace transforms** are functions for `t > 0`, and a factor
  `heaviside(t)` is left out, as SageMath's default algorithm does it. Later
  steps such as `heaviside(t - 2)` stay, and so do `dirac_delta(t)` and its
  derivatives. They are part of the answer: without them, `laplace` doesn't give
  the original back. What is no transform of a function that starts at 0, such
  as `exp(2*s)`, stays unevaluated. Powers are the exception: `sqrt(s)` gives
  `-1/2/(sqrt(pi)*t^(3/2))`, whose own integral diverges at 0.
- **`simplify`** uses the assumptions of the session. A relation stays a
  relation: one that always holds becomes `0 == 0`, and one that never holds
  `1 == 0`.
- **Equations** are solved in the complex numbers. Inequalities, equations
  with `domain="real"`, and those for a variable that is known to be real are
  solved in the real numbers.
  - A new variable such as `k_1` in a solution stands for every integer, and
    `r_1` in the solution of a system for every value. SageMath isn't told so:
    `assume(k_1, "integer")` if you compute with it.
  - **If the equation itself is in the list, there may be more solutions** than
    those before it.
  - Solutions with parameters are the generic ones. `a*x == 7` gives `7/a`
    and doesn't mention `a == 0`.
  - `[x == x]` means that every complex number is a solution, and
    `[x < +Infinity]` that every real number is one, as far as the
    assumptions about `x` allow it.
  - The options `multiplicities`, `explicit_solutions`, and `to_poly_solve` are
    refused.

### Assumptions

Bela knows what `assume` and `var(..., domain=...)` say about a single
variable: `assume(x, "integer")`, `assume(x > 2)`, `assume(abs(x) < 1)`, and so
on. It is not told about relations between two variables, such as
`assume(x > y)`.

The variable of a definite integral, a sum, a product, or a transform is another
one than that of `assume`, and so is the variable of a limit: after
`assume(x > 0)`, the integral of `sgn(x)` from -3 to 3 is still 0. But SageMath
itself applies some assumptions as soon as you write an expression: `abs(x)`
becomes `x`.

## Converting expressions yourself

```python
from sympy_bela.sage import to_bela, to_sage

expression = to_bela(sin(x)^2 + cos(x)^2)
to_sage(expression.simplify())
# 1
```

Bela's other functions are in `sympy_bela.sympy`, under the names that SymPy
gives them. This is how to use one that has no `algorithm="bela"`, such as
`dsolve`:

```python
from sympy_bela import sympy

f = function("f")
to_sage(sympy.dsolve(to_bela(diff(f(x), x) == 3*f(x)), to_bela(f(x))))
# f(x) == C1*e^(3*x)
```

Convert back before you go on in SageMath. `2*to_bela(x)` is an expression of
SageMath and `to_bela(x)*2` one of Bela, as with objects of SymPy: the left
operand decides. `to_sage(expression)` and `SR(expression)` say clearly what you
get, and functions such as `sin` need one of them.

`to_bela` takes numbers, symbolic expressions, equations, polynomials, matrices,
vectors, lists, tuples, and dictionaries, and keeps numbers exact or at their
precision. A vector becomes a matrix with one column:
`vector(to_sage(m).column(0))` turns it back.
`to_bela(x, assumptions=False)` leaves out what the session assumes. Finite
sets become SageMath's sets; for other sets, `to_sage` raises
`ConversionError`. Objects of SymPy are refused by both functions: the two
libraries are not mixed.

Some values differ between the two systems:

- On their branch cuts, some functions of SageMath take the value from the other
  side for real numbers, or have none: `arctanh(3)` has the imaginary part `pi/2`
  in SageMath and `-pi/2` in Bela, and `arccos(3).n()` is `NaN`. `arccosh`,
  `arcsech`, `dilog`, `bessel_Y`, and the Bessel functions of half-integer order
  have such arguments, too. For a number that is already in the expression,
  `to_sage` writes the value so that `.n()` is right. A number that you put into
  such a function later gets SageMath's branch: `dilog(9).n()` lacks its
  imaginary part. Use a complex number then: `dilog(CC(9))`, or `arccos(CC(3))`.
- `heaviside(0)` has no value in SageMath, and 1/2 in Bela.
- SageMath can't differentiate `cases` expressions. Differentiate in Bela
  first, and then convert.

## Tests

From a checkout, `just test-sage --sage /path/to/sage` runs the tests in
`tests/py/sage` inside SageMath, first beside SymPy and then in place of it.
Its installation is not changed. Without SageMath, these tests are skipped.
