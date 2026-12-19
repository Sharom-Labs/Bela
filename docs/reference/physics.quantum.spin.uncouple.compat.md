<!-- Hand-written compatibility reference. -->
# `sympy.physics.quantum.spin.uncouple`

Change a coupled spin state to a linear combination in the product basis.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Uncoupling returns structured spin states and amplitudes, not scalar expressions.

## Domain and assumptions

The component spins and coupling scheme must describe the input state. Only projections adding up to the input total projection contribute; the stretched triplet state below has one term.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.physics.quantum.spin import JzKetCoupled, uncouple
h = s.Rational(1, 2)
print(uncouple(JzKetCoupled(1, 1, (h, h))))
```

```text
|1/2,1/2>x|1/2,1/2>
```
