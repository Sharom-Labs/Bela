<!-- Hand-written compatibility reference. -->
# `sympy.stats.rv.probability`

Measure the probability of an event under the specified random-variable model.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** Random-variable identity, events, and conditional probabilities need a typed probability model.

## Domain and assumptions

Use an event such as a relational expression over random variables. Conditional probability requires a meaningful conditioning law. In the example, two of six equally likely outcomes satisfy the inequality.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
from sympy_bela.stats import Die, P
d = Die('D', 6)
print(P(d > 4))
```

```text
1/3
```
