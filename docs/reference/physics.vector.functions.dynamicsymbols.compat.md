<!-- Hand-written compatibility reference. -->
# `sympy.physics.vector.functions.dynamicsymbols`

Construct undefined functions of the mechanics time symbol, or time derivatives of those functions.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Undefined function identity and the compatibility time-symbol configuration are not a portable signature.

## Domain and assumptions

Use names (or name ranges) and a nonnegative derivative order. The default variable is `t`. A dynamic symbol is a function of time, not an ordinary scalar `Symbol` with the same name.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.physics.vector import dynamicsymbols
print(dynamicsymbols('q', 1))
```

```text
Derivative(q(t), t)
```
