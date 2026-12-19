<!-- Hand-written compatibility reference. -->
# `sympy.logic.boolalg.BooleanFunction.diff`

Compute the Boolean derivative: compare the outputs when a Boolean variable is flipped.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** The Boolean parser, unevaluated connective shape and Boolean derivative rules are not represented by the scalar typed contract.

## Domain and assumptions

Use a Boolean formula and a Boolean variable. The result measures dependence under a flip, not a real derivative; a flip of the identity always changes it.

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
print(s.And(x, True, evaluate=False).diff(x))
```

```text
1
```
