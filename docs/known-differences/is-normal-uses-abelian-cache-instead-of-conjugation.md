# `is_normal` uses an abelian cache instead of testing conjugation

Pinned SymPy 1.14.0 reports `True` for this nonnormal subgroup:

```python
from sympy.combinatorics.named_groups import CyclicGroup, SymmetricGroup

CyclicGroup(3).is_normal(SymmetricGroup(4), strict=False)
```

In the natural embedding, `CyclicGroup(3)` fixes point 3. Conjugating
its generator `(0 1 2)` by `(2 3)` gives `(0 1 3)`, which moves point 3
and therefore lies outside the subgroup. A subgroup being abelian is
not a substitute for testing ambient conjugation. The seed-883 replay
enumerated both groups from their generators and verified `False` on
native sympy-Bela and on the SymPy dialect.

Replay descriptor: `tests/py/combinatorics/data/is_normal_cache.json`.

The mutation `CyclicGroup(4).is_normal(SymmetricGroup(4), strict=False)`
also returned `True` upstream. Conjugating `(0 1 2 3)` by `(2 3)` gives
`(0 1 3 2)`, which is not a power of `(0 1 2 3)`.
