# Saving expressions

`to_bytes` turns an expression into bytes, and `from_bytes` gives it back:

```python
import sympy_bela.sympy as s
from sympy_bela import from_bytes, to_bytes

x = s.Symbol("x", positive=True)
data = to_bytes(x**2 + 1)
assert from_bytes(data) == x**2 + 1
```

The bytes are a complete file. Write them to one if you like:

```python
from pathlib import Path

Path("answer.bela").write_bytes(data)
answer = from_bytes(Path("answer.bela").read_bytes())
```

**Every later version of sympy-Bela can read them.** What you get back is the same in
every detail: the assumptions, the order of the arguments, the precision of
floating-point numbers, and expressions that are held unevaluated. A `Dummy`
stays the same symbol, so expressions from two files that share one still cancel.

## What can be saved

- Expressions with symbols, numbers, functions, derivatives, integrals, sums,
  products, and limits
- Undefined functions, such as `Function("f")`
- Equations, inequalities, logic, and sets
- Matrices and matrix expressions
- Polynomials (`Poly`) in symbols and simple functions, such as `sin(x)`, but
  not yet in `sqrt(x)` or `exp(x)`, nor over algebraic fields
- `None`, `bool`, `int`, `float`, `complex`, `str`, and `tuple`, `list`, `dict`,
  `set`, and `frozenset` of all these

So you can save several results at once:

```python
f = s.sin(x)
data = to_bytes({"f": f, "df": f.diff(x), "steps": [1, 2]})
assert from_bytes(data)["df"] == s.cos(x)
```

A list or matrix that occurs twice comes back as one object, as it was.

Everything else raises a `TypeError` that says what cannot be stored, and where
it is. That includes the classes of your own program: a file cannot bring back
their code. Units, tensors, geometry, statistics, and quantum mechanics are not
supported yet.

`Dict`, integral transforms such as `LaplaceTransform`, matrix factorizations,
polynomials with algebraic coefficients such as `sqrt(2)`, and functions
without arguments, such as `sin` itself, can't be stored yet either.

[The complete list](../file-format-classes.md) has all classes.

### Derivatives of compositions

The derivative of `f(g(x))` holds a `Subs`, and nearly all of them can be saved.
A `Subs` is refused, with the reason, if making it again could take long. For
`f(inner).diff(x)` that is so if `inner` has

- a function of several constants that can be slow to compute, such as
  `besseli(0, 1)`, `besselk(0, 1)`, `elliptic_f(1, 2)`, or
  `polylog(2, Rational(1, 3))`; `zeta(3)`, `besselj(0, 1)`, and `log(2)` are fine;
- a large number in a special function, such as `zeta(17)` or
  `gamma(Rational(41, 3))`;
- an integral;
- a `Piecewise` with a constant piece, such as `(0, True)`;
- a very high power, such as `x**5000`.

The derivative of `jacobi(n, a, b, x)` by its degree `n` is refused, too, if `n`
is an expression such as `x**2 + 1`. Later versions may accept more.

## Files from other people

Reading a file never runs code from it, unlike `pickle`. A damaged file raises
a `ValueError`, and reading takes no longer than its size justifies.

The expression itself can still be anything. A small file can hold
`10**(10**9)`, unevaluated. Reading it is quick, but computing or printing it is
not.

## Several versions of Bela

An older Bela can't read a file that uses something newer. It raises a
`ValueError` that names the version that you need.

Don't compare bytes to find out whether two expressions are equal; compare the
expressions. Two equal expressions can differ in details that the bytes keep, and
another version of Bela may write other bytes for the same expression. The same
computation can also give another form of its answer when you run it again, and
then its bytes differ too.

## Compared with other ways

| | Use it for |
| --- | --- |
| `to_bytes` | Keeping results, and sending them to another program or person |
| `pickle` | Passing objects between processes of the same program, with any class. Never read a pickle that you don't trust |
| `srepr` | Text that people can read, and that SymPy understands |

The bytes are not compressed. For large files, `zlib.compress(data)` makes them
smaller.

[The file format](../file-format.md) is documented, for programs in
other languages.
