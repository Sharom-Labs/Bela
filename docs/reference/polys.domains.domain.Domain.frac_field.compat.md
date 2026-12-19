<!-- Hand-written compatibility reference. -->
# `sympy.polys.domains.domain.Domain.frac_field`

Construct a rational-function field over a coefficient domain with specified formal generators.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Domain and fraction-field objects, including generators, are not ABI values.

## Domain and assumptions

Use distinct generators and a supported exact coefficient domain. Over `QQ`, coefficients are rational and rational-function denominators must be nonzero polynomials. Field elements are not general symbolic expressions.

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
print(s.QQ.frac_field(x))
```

```text
QQ(x)
```
