<!-- Hand-written compatibility reference. -->
# `sympy.physics.quantum.spin.couple`

Change a tensor product of spin states to a total-angular-momentum basis using Clebsch–Gordan coefficients.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Spin tensor products and coupled-state labels do not have portable typed representations.

## Domain and assumptions

Use compatible spin axes and integer or half-integer labels with valid projections. Coupling order matters for more than two spins. The highest-weight product below has only the total-spin-one component.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.physics.quantum.spin import JzKet, couple
from sympy_bela.physics.quantum import TensorProduct
h = s.Rational(1, 2)
assert couple(TensorProduct(JzKet(h, h), JzKet(h, h))).doit().j == 1
print('total spin: 1')
```

```text
total spin: 1
```
