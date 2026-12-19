<!-- Hand-written compatibility reference. -->
# `sympy.solvers.solveset.solveset_real`

Solve a scalar expression equal to zero, or an equation, with the unknown restricted to the real numbers.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Real sets can include intervals or conditional/infinite families; the portable finite-list result cannot express those cases.

## Domain and assumptions

The real domain constrains candidates, not the branches of powers or logarithms. Results are sets; infinite or unresolved cases need not be finite enumerations and can include a `ConditionSet`.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

## SymPy differences

See [principal-branch candidates in pinned SymPy](../known-differences/solveset-principal-branch-candidates.md) for the corrected cases and the compatibility restrictions. A real domain does not make a principal cube root the real cube root.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
x = s.Symbol('x')
from sympy_bela.solvers.solveset import solveset_real
print(solveset_real(x**2, x))
```

```text
{0}
```
