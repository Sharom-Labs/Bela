# Get started with sympy-Bela

Bela is a Rust symbolic mathematics engine with a Python API modeled on
SymPy. It is alpha software, not a complete replacement. Check the
[differences from SymPy](../differences-from-sympy.md) before migrating a project.

## Install

In a uv project, install with `uv add sympy-bela`. In an active Python
environment, use `python -m pip install sympy-bela`. If you want to
build from a checkout, see [source setup](../contributing/setup.md).

## A 10-minute tour

**Minutes 0–3: build expressions.** `import sympy_bela.sympy as sympy` only sets a name
in your file; it doesn't change what other libraries import. Symbols are
exact, and `Rational(1, 3)` stays exact where Python's `1 / 3` would be a float.

```python
import sympy_bela.sympy as sympy

x = sympy.Symbol("x")
f = (x + 1)**2
assert sympy.expand(f) == x**2 + 2*x + 1
assert f.subs(x, sympy.Rational(1, 3)) == sympy.Rational(16, 9)
```

**Minutes 3–8: differentiate, integrate, solve.** Here `solve` treats its
expression as equal to zero. The definite integral has exact bounds.

```python
import sympy_bela.sympy as sympy

x = sympy.Symbol("x")
assert sympy.diff(sympy.sin(x), x) == sympy.cos(x)
assert sympy.integrate(x**2, (x, 0, 3)) == 9
assert set(sympy.solve(x**2 - 4, x)) == {-2, 2}
```

**Minutes 8–10: try the import hook.** In a **fresh process**, import
`sympy_bela.auto` before importing SymPy or anything that imports it. This
routes later `sympy` imports and doesn't replace any installed package.
Python children inherit the opt-in through `BELA_AUTO=1` when normal site
initialization is enabled. Missing compatibility modules raise `ImportError`.

```python
import sympy_bela.auto
import sympy
from sympy_bela import sympy as dialect

assert sympy is dialect
```

Next: [more SymPy-compatible examples](../user/getting-started.md) and
[known differences from SymPy](../differences-from-sympy.md).
