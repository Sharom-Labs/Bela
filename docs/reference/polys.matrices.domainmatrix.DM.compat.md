<!-- Hand-written compatibility reference. -->
# `sympy.polys.matrices.domainmatrix.DM`

Build a `DomainMatrix` from rows and an explicit coefficient domain.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** The typed dense matrix carries cells but no coefficient domain or storage representation.

## Domain and assumptions

Rows must be rectangular and entries convertible to the declared domain. The domain controls arithmetic, so `ZZ` is not interchangeable with `QQ` when division is required.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.polys.matrices import DM
print(DM([[1, 2]], s.ZZ).to_Matrix())
```

```text
Matrix([[1, 2]])
```
