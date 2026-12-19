<!-- Hand-written compatibility reference. -->
# `sympy.stats.rv.density`

Return the distribution or a density/mass representation for a random expression.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Random-variable identity, distributions, and callable density results lack portable types.

## Domain and assumptions

The carrier depends on the distribution: discrete cases may return a mapping or mass function and continuous cases a density. For a fair six-sided die, the mass at each outcome is `1/6`.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.stats import Die, density
print(density(Die('D', 6))[1])
```

```text
1/6
```
