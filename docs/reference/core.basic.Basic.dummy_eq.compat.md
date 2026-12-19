<!-- Hand-written compatibility reference. -->
# `sympy.core.basic.Basic.dummy_eq`

Compare expression trees while allowing a dummy symbol on the left to match a designated symbol on the right.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Dummy identity and alpha-renaming are not preserved by the portable expression codec.

## Domain and assumptions

Use `Basic` expressions. This is a structural comparison after a dummy substitution, not general mathematical equivalence or a test that all free symbols may be renamed.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
x = s.Symbol('x')
print((s.Dummy('a') + 1).dummy_eq(x + 1))
```

```text
True
```
