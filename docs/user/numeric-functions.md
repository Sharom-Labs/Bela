# Fast numeric functions

`lambdify` turns an expression into a function of numbers. With
`modules="bela"` the function runs on sympy-Bela's own evaluator, and not as
generated Python code:

```python
import sympy_bela.sympy as s

x, y = s.symbols("x y")
F = s.Matrix([s.sin(x * y), s.exp(x) * y])
f = s.lambdify((x, y), F.jacobian([x, y]), modules="bela")
print(f(0, 2.0))
```
```text
[[2. 0.]
 [2. 1.]]
```

It helps most where you call a function of a long expression many times with
single numbers, as a solver does. Bela computes a part that occurs several times
once, so `cse=True` isn't needed. For arrays, ordinary `lambdify` with `cse=True`
can be faster.

- Arguments are numbers or NumPy arrays, nested in lists as in the first argument
  of `lambdify`. They can be complex.
- Results have the form of the expression: a number, a list, a tuple, or an array
  for a matrix. Only arrays and matrices need NumPy.
- Any function that `N` can evaluate can occur in the expression. One without a
  fast version, such as `erf` or `besselj`, takes some microseconds for each value,
  and an elliptic integral some hundred. The value is right even where rounding
  the argument would lose the side of a branch cut.
- A `Piecewise` can have any conditions made of comparisons, `And`, `Or`, `Not`, and
  the other logical functions. A division by zero in a branch that isn't chosen
  doesn't matter, and where no condition is true, the value is `nan`.

## When Bela can't do it

For a function of your own, a sparse matrix, or an option such as `printer`, you get
one `LambdifyFallbackWarning` with the reason, and the ordinary function of
`lambdify`. The same happens in a call with a number that isn't a machine number,
such as `2**60 + 1` or a `Fraction`. To get an error instead:

```python
import warnings
from sympy_bela import LambdifyFallbackWarning

warnings.simplefilter("error", LambdifyFallbackWarning)
```

## What differs from ordinary `lambdify`

- Results are always floating-point numbers: `f(1)` is `2.0`, not `2`, for `x + 1`.
- Dividing by zero gives `inf` or `nan`, as with arrays, and never a
  `ZeroDivisionError`. There are no NumPy warnings.
- A real argument outside the real domain gives `nan`, also for `x**(1/3)` with a
  negative number, where plain Python numbers give a complex one. Pass a complex
  number to get the complex value: `f(-8 + 0j)`.
- A constant that isn't real, such as `I` or `acos(3)`, makes Bela calculate the
  whole expression with complex numbers. Then `sqrt(x)` in it is `1j` at -1.
- On a branch cut you get the value of `N`, whatever the sign of a zero: `asin(2)`
  is `1.57 - 1.32*I`, and NumPy has `1.57 + 1.32j`.
- `loggamma` of a negative number is `nan`, as its value isn't real. SciPy returns
  the logarithm of the absolute value.
- An order of numbers that aren't real, such as `x > 1` for `x = 2j`, has no truth
  value, and a `Piecewise` that depends on it is `nan`. NumPy compares the real
  parts first. The same holds for `sqrt(x) > 1` or `Eq(im(log(x)), 0)` where `x` is
  a real number and `sqrt(x)` or `log(x)` isn't. In all other cases a comparison
  with `nan` is false, as in NumPy, except inside the argument of a function without
  a fast version, such as `erf(Piecewise(...))`: this is `nan` if any of its
  variables is.
- `Heaviside` of `nan` is `nan`, and 1 with NumPy.
- A matrix with some constant entries accepts arrays. The array for a matrix has
  the shape of the matrix, followed by that of the arguments.
