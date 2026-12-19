<!-- Hand-written compatibility reference. -->
# `sympy.polys.domains.domain.Domain.old_poly_ring`

Construct the legacy polynomial-ring carrier over a coefficient domain.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Legacy polynomial-ring objects cannot be represented as portable expression results.

## Domain and assumptions

Supply formal generators independent of the coefficient domain. Over `QQ`, the elements are polynomials with rational coefficients and nonnegative integral powers. This legacy carrier is distinct from the sparse ring returned by `ring`.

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
print(s.QQ.old_poly_ring(x))
```

```text
QQ[x]
```
