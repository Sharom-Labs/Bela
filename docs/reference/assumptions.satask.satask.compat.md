<!-- Hand-written compatibility reference. -->
# `sympy.assumptions.satask.satask`

Use satisfiability of known facts and their negations to decide an assumptions predicate.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** The Boolean predicate language and three-valued satisfiability result need portable types.

## Domain and assumptions

Pass an applied predicate and consistent Boolean assumptions. If both truth values remain possible using the encoded facts, the answer is `None`, not `False`. Optional search limits can affect what is decided.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No divergence is catalogued for `satask` itself. The separately documented [nonzero predicate bug](../known-differences/ask-nonzero-of-imaginary-magnitudes-and-powers.md) is a witness against `ask`, not against this direct SAT entry point.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
x = s.Symbol('x')
from sympy_bela.assumptions.satask import satask
print(satask(s.Q.real(x), s.Q.positive(x)))
```

```text
True
```
