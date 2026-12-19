<!-- Hand-written compatibility reference. -->
# `sympy.stats.rv.expectation`

Compute the expected value of a random expression, optionally conditioned on an event.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Random-variable identity, joint distributions, and conditioning cannot be preserved by the scalar wire.

## Domain and assumptions

Use random variables with specified laws and a well-defined expectation. Support, integrability and conditioning on a nonzero-probability event matter. A fair six-sided die has mean `(1+2+3+4+5+6)/6`.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.stats import Die, E
print(E(Die('D', 6)))
```

```text
7/2
```
