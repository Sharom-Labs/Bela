<!-- Hand-written compatibility reference. -->
# `sympy.physics.quantum.qapply.qapply`

Apply operators to quantum states, distribute over suitable sums, and optionally evaluate inner products.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Bra, ket, operator and inner-product objects need a shared noncommutative wire representation.

## Domain and assumptions

The expression must contain quantum objects in compatible bases or representations. Unsupported actions can remain unevaluated. Set `ip_doit=False` to keep the inner product as an object.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.physics.quantum import Bra, Ket, qapply
print(qapply(Bra(0)*Ket(0), ip_doit=False))
```

```text
<0|0>
```
