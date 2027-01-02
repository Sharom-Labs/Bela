<!-- Hand-written compatibility reference. -->
# `sympy.assumptions.ask.ask`

Ask whether a predicate follows from the supplied facts. The result is `True`, `False`, or `None` for unknown.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Predicates, assumption contexts and three-valued truth are not portable typed values.

## Domain and assumptions

Use predicates such as `Q.even(4)` and consistent Boolean assumptions. Explicit facts and the assumptions context are not the same as a universal statement with no hypotheses.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

sympy-Bela corrects [wrong nonzero answers on the imaginary axis](../known-differences/ask-nonzero-of-imaginary-magnitudes-and-powers.md) from SymPy 1.14; `Q.nonzero` is a real predicate.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
print(s.ask(s.Q.even(4)))
```

```text
True
```
