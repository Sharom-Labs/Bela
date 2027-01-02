# Switching from SymPy

Import the opt-in module before anything imports `sympy`:

```python
import sympy_bela.auto
import sympy

x = sympy.Symbol("x")
print(sympy.factor(x**2 - 1))
```
```text
(x - 1)*(x + 1)
```

To use sympy-Bela in only one module, write `import sympy_bela.sympy as sympy`.
This does not redirect other modules. Do not mix objects from Bela and
from a separately installed SymPy in one calculation.

## Compare the behavior your code relies on

Start with expressions and assumptions that already have known results in
your application. For an identity, compare exact expressions or evaluate
it on points in its domain. In printed output, Bela may display inequalities
in increasing direction, so `x > 0` displays as `0 < x`.

As in SymPy, `solve` gives the generic root of an affine equation. Ask for
the conditions to see which values of the parameters it leaves out:

```python
import sympy_bela.sympy as s

a, x = s.symbols("a x")
assert s.solve(a*x - 1, x) == [1/a]
answer = s.solve(a*x - 1, x, bela={"conditions": True})
assert answer.conditions == [s.Ne(a, 0)]
```

For known differences and their evidence, see [How Bela differs from
SymPy](../differences-from-sympy.md). When reporting a discrepancy, give the
smallest reproducible expression, its assumptions, the expected result,
and the versions involved.
