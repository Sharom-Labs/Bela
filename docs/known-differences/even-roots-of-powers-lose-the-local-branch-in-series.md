# Even roots of powers can lose their local branch in series

Pinned SymPy 1.14.0 expands `sqrt((x - 1)**2)` as `x - 1` at zero.
On the real interval around zero the principal square root is `1 - x`.
Similarly, the limit of `(sqrt((x - 3)**2) - 3)/x` at zero is `-1`, not
`-oo`. The expression is exactly `-1` for nonzero real `x` near zero.

sympy-Bela preserves the principal branch when expanding a fractional power
of a numeric power. A positive local coordinate does not make its
shifted base positive.

```python
import sympy

x = sympy.Symbol('x')
sympy.sqrt((x - 1)**2).nseries(x, 0, 3)
sympy.limit((sympy.sqrt((x - 3)**2) - 3)/x, x, 0)
```
