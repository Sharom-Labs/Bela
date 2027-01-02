# `(oo + 1/sqrt(n)).is_extended_positive` is True for negative `n`

For `n < 0`, `1/sqrt(n)` is imaginary, so `oo + 1/sqrt(n)` is infinity
plus an imaginary number: not real, so not positive.

```python
>>> import sympy as sp
>>> n = sp.Symbol("n", negative=True)
>>> e = sp.oo + 1/sp.sqrt(n)
>>> (1/sp.sqrt(n)).is_imaginary
True
>>> e.is_extended_positive
True
>>> e.is_extended_real   # after the query above
True
```

Asked first, on a fresh expression, `e.is_extended_real` is False, so the
answers depend on query order and contradict each other.

The cause is `Add._eval_is_extended_positive` in `sympy/core/add.py`. When a
term is infinite it records the sign of that term (`saw_INF`). Each other
term that is neither positive, nonnegative nor nonpositive only sets
`unknown_sign`, which is never consulted when an infinite term was seen,
so the infinite term's sign is returned:

```python
if saw_INF:
    if len(saw_INF) > 1:
        return
    return saw_INF.pop()
```

A term that is not real, here an imaginary one, should make the sum not
positive, or at least unknown.

sympy-Bela originally ported this rule unchanged.

Hunt 4 reproduced this in both Bela and black-box SymPy 1.14.0, for
both signs of infinity. Querying the dominant sign first returns `True`
and subsequently makes `is_extended_real` return `True`. The real part
cannot remove the nonzero imaginary part. Bela now requires any term of
otherwise unknown sign to be extended real before it uses the infinity
shortcut. The guard does not require other terms to have a known sign.
See `tests/py/core/add/test_add_infinite_sign.py`.
