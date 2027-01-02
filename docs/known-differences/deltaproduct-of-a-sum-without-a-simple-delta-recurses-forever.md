# `deltaproduct` of a sum without a simple delta recurses forever

Pinned SymPy 1.14 and master `33ba4758`:

```python
from sympy import KroneckerDelta, symbols
from sympy.concrete.delta import deltaproduct
x, y = symbols('x y')
deltaproduct(1 + KroneckerDelta(x, 2), (y, 1, 3))
# RecursionError; correct result is (KroneckerDelta(2, x) + 1)**3
```

For a sum, `deltaproduct` looks for a term with a simple delta in the
product variable and splits the product at its position. When no term has
one (here the delta does not involve `y`), `delta` stays None and
`newexpr = f.func(*terms)` rebuilds `f` itself, so the call recurses with
the same arguments until RecursionError. Such a sum does not depend on the
position of a delta in the variable, so the product is the plain
`product(f, limit)`: `(1 + KroneckerDelta(2, x))**3`, as multiplying out the
three equal factors gives. sympy-Bela returns the plain product (it raised an
AttributeError before). Tested by `test_deltaproduct_without_simple_delta`
in `tests/py/concrete/test_delta.py`.

Number allocated after merging `gated`; its highest number was 19. 20 is
pass 7's, and 21 and 22 are already taken on unmerged branches
(`fix/verified-integral-branches-9`, `ops/b7-quantum-stats-state`), so this
entry takes 23 to stay unambiguous.
