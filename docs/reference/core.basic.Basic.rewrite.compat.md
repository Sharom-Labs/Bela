<!-- Hand-written compatibility reference. -->
# `sympy.core.basic.Basic.rewrite`

Ask an expression to express itself using a target function or representation, optionally selecting which source functions to rewrite.

Hand-written compatibility reference (not a typed declaration).

**Typed handover deferred:** The target is a callable or class and the result can require branch-aware complex expression encoding.

## Domain and assumptions

Use symbolic objects and a supported target. With the default deep traversal, matching subexpressions can be rewritten; an unavailable rewrite may leave the expression unchanged. Respect the domain and principal branches of both representations.

## Evidence and availability

The compatibility call does not return an evidence envelope (`unsupported` as a compatibility registration).

No independent result checker is listed for this operation. A related scalar or matrix operation does not certify this result carrier.

## SymPy differences

sympy-Bela adopts the corrected signs for the `li` and `erfi` rewrites in [upstream corrections reproduced against SymPy 1.14](../known-differences/upstream-reported-correction-adopted-by-bela.md).

## Python — native-backed SymPy dialect

This method is available through the native-backed `bela` Python API. There is no separate opt-in `bela` entry point for it; the example exercises that same API under the SymPy dialect.

```python
import sympy_bela.sympy as s
x = s.Symbol('x')
print(s.cos(x).rewrite(s.exp))
```

```text
exp(I*x)/2 + exp(-I*x)/2
```
