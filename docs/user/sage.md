# Using Bela in SageMath

Bela supports SageMath since version 0.1.2. You need SageMath itself, with
Python 3.11 or newer, installed in [the usual
way](https://doc.sagemath.org/html/en/installation/index.html). Then install
Bela with SageMath's own `pip`:

```console
sage -pip install --user "sympy-bela>=0.1.2"
```

This puts Bela into your own Python packages; SageMath itself stays as it is.

`uv add sympy-bela` is not enough here: it installs Bela into the Python
environment of your project, and SageMath has its own Python, which doesn't look
there. It is the right command for using Bela without SageMath. Bela doesn't
install SageMath, and doesn't need it otherwise.

The two ways to use it answer different needs:

| | What changes |
| --- | --- |
| `algorithm="bela"` | You choose Bela call by call for `integrate`, `limit`, `sum`, and `solve`. SymPy stays available for comparison. |
| `BELA_AUTO=1` | Bela takes the place of SymPy: all that SageMath computes with SymPy, it computes with Bela. |

## `algorithm="bela"`

```python
import sympy_bela.sage
sympy_bela.sage.enable()

x, k = var("x, k")
integrate(x^2*exp(-7*x), x, algorithm="bela")
# -1/343*(49*x^2 + 14*x + 2)*e^(-7*x)
limit(abs(x - 7)/(x - 7), x=7, algorithm="bela")
# und
sum(1/(k*(k + 4)), k, 1, oo, algorithm="bela")
# 25/48
solve(x^2 - 2*x - 15 < 0, x, algorithm="bela")
# [[x > -3, x < 5]]
```

`enable()` affects these four functions, their other names `integral` and
`lim`, and the methods of the same names. Calls without `algorithm="bela"`
give the same results as before. `disable()` takes the algorithm away again,
and `is_enabled()` tells the state.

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

- What Bela can't compute comes back unevaluated, not as an error.
- A function without a checked counterpart in Bela gives a `ConversionError`,
  which is a `NotImplementedError`.
- **Integrals.** An integral that diverges to infinity is `+Infinity` or
  `-Infinity`. If it diverges in another way, such as `1/x` from -1 to 1, it is
  `NaN`. For a function made with `piecewise`, use its method:
  `f.integrate(x, 0, 7, algorithm="bela")`. The function
  `integrate(f, x, 0, 7)` refuses it, whichever algorithm you name, because
  SageMath tries to evaluate `f` first.
- **Limits.** `und` means that the two one-sided limits exist and differ. `ind`
  means that the function stays bounded without a limit. `Infinity` without a
  sign means that only the absolute value has a limit.
- **Sums.** The variable of the sum and an endpoint that is a variable stand for
  integers. The variable goes from the first endpoint in whole steps as long as
  it doesn't pass the last one, so that a sum from 3 to 1 is 0. A formula with a
  variable endpoint is right only if the last endpoint isn't smaller than the
  first one. A sum that needs a condition gives a `cases` expression.
- **Equations** are solved in the complex numbers. Inequalities, equations
  with `domain="real"`, and those for a variable that is known to be real are
  solved in the real numbers.
  - A new variable such as `k_1` in a solution stands for every integer, and
    `r_1` in the solution of a system for every value.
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
variable: `assume(x, "integer")`, `assume(x > 2)`, and so on. It is not told
about relations between two variables, such as `assume(x > y)`.

## Bela in place of SymPy

Set `BELA_AUTO` before SageMath starts:

```console
BELA_AUTO=1 sage
```

Then `algorithm="sympy"` and `import sympy` mean Bela:

```python
integrate(x^2*exp(-7*x), x, algorithm="sympy")
```

A notebook that isn't started from this shell needs the variable in the
settings of its kernel. In `kernel.json`, add `"env": {"BELA_AUTO": "1"}`.

`sympy_bela.sage.algorithm_libraries()` tells which library is behind
each `algorithm=` name:

```python
import sympy_bela.sage
sympy_bela.sage.algorithm_libraries()
# such as {'sympy': 'SymPy 1.14.0', 'bela': 'Bela 0.1.2'}
```

With `BELA_AUTO=1`, both names give Bela, also after `enable()`.

Only what SageMath computes with SymPy gets faster. By default, `limit`,
`solve`, and `sum` use Maxima.

## Converting expressions yourself

```python
from sympy_bela.sage import to_bela, to_sage

expression = to_bela(sin(x)^2 + cos(x)^2)
to_sage(expression.simplify())
# 1
```

`to_bela` takes numbers, symbolic expressions, equations, matrices, vectors,
lists, tuples, and dictionaries, and keeps numbers exact or at their precision.
`to_bela(x, assumptions=False)` leaves out what the session assumes. Finite
sets become SageMath's sets; for other sets, `to_sage` raises
`ConversionError`. Objects of SymPy are refused by both functions: the two
libraries are not mixed.

Some values differ between the two systems:

- On their branch cuts, `arctanh` and `arccoth` take the value from the other
  side. `arctanh(3)` has the imaginary part `pi/2` in SageMath and `-pi/2` in
  Bela. Elsewhere the functions agree.
- `heaviside(0)` has no value in SageMath, and 1/2 in Bela.
- SageMath computes some numeric values of real arguments without their
  imaginary part. `arccos(3).n()` is `NaN`, but `arccos(CC(3))` has a value.
- SageMath can't differentiate `cases` expressions. Differentiate in Bela
  first, and then convert.

## Tests

From a checkout, `just test-sage --sage /path/to/sage` runs the tests in
`tests/py/sage` inside SageMath, first beside SymPy and then in place of it.
Its installation is not changed. Without SageMath, these tests are skipped.
