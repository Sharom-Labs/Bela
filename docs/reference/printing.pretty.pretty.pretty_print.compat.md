<!-- Hand-written compatibility reference. -->
# `sympy.printing.pretty.pretty.pretty_print`

Print the pretty representation to standard output instead of returning a formatted string.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** The operation writes to a host stream and returns None; use the pure typed pretty-matrix text operation instead.

## Domain and assumptions

Choose ASCII or Unicode explicitly for a reproducible terminal example. The call’s purpose is output, not expression evaluation; use `pretty` to obtain the string.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

No operation-specific divergence is documented in the [pinned SymPy bug index](../known-differences-index.md). This is not a blanket parity guarantee.

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
s.pretty_print(s.Matrix([[1, 2]]), use_unicode=False)
```

```text
[1  2]
```
