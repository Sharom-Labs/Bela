<!-- Hand-written compatibility reference. -->
# `sympy.polys.domains.domain.Domain.map`

Convert a sequence of values into elements of a coefficient domain.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Domain-dependent element conversion needs a portable domain and coefficient representation.

## Domain and assumptions

Values must be convertible into the target domain; for example a nonintegral rational cannot be converted exactly to `ZZ`. Results are domain elements, not necessarily sympy-Bela expression objects.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
print(s.ZZ.map([1, 2, 3]))
```

```text
[1, 2, 3]
```
