# `hyper` cancels a terminating parameter pair

Pinned SymPy 1.14.0 cancels parameters shared by the numerator and the
denominator lists when it constructs `hyper`, including a nonpositive
integer `-m` that decides where the series stops. DLMF 15.2 gives two
readings of `F(-m, b; -m; z)`: 15.2.5 takes the limit in `a` first, so the
series stops after `m + 1` terms, and 15.2.6 ties `a` to `c`, which gives
`(1 - z)**(-b)`. SymPy's constructor uses the second reading and its numerical
evaluation of the same node uses the first, so the `evaluate` flag changes the
number:

```python
from sympy import S, hyper, Symbol

x = Symbol('x')
print(hyper([-2, 1], [-2], x))                                    # hyper((1,), (), x) = 1/(1 - x)
print(hyper([-2, 1], [-2], S.Half).evalf())                       # 2.00000000000000
print(hyper([-2, 1], [-2], S.Half, evaluate=False).evalf())       # 1.75000000000000
```

mpmath agrees with the unevaluated node: `hyp2f1(-2, 1, -2, 0.5) = 1.75 =
1 + 1/2 + 1/4`. For a symbolic parameter, `hyper([a, 1], [a], x)` becomes
`hyper((1,), (), x)`, which is the continuous extension in `a` but not the
15.2.5 value at `a = -2`.

Cancelling a pair `-m` keeps the value under both readings only when another
numerator parameter `-n` with `n <= m` remains, as in SymPy's own
`hyper((-6, -7, -5), (-6, -6), 1)` test. Since both readings are in DLMF
and SymPy's constructed form is a stable part of its API (`hyperexpand`
and its tests start from it), the SymPy dialect keeps the cancellation. The
native API must pick one reading and use it in both construction and
evaluation (T0415).

The replay seed is
`tests/py/fuzz/document_seeds/hyper-cancels-a-terminating-parameter-pair.json`.
