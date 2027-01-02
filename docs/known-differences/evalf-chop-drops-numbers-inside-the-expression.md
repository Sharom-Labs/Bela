# `evalf` with `chop` drops small numbers on the way to the result

`chop=True` is for a result, or a part of it, that is smaller than the
requested digits can show. SymPy 1.14.0 applies it to each number that the
evaluation meets, so a small factor or argument becomes 0:

```python
>>> from sympy import *
>>> N(sqrt(10**6 + 1)/1000, 1, chop=True), N(sqrt(10**6 + 1)/1000, 1)
(0, 1.)
>>> e = sqrt(2) - sqrt(2*10**40 + 1)/10**20
>>> N(e, 15, chop=True), N(e, 15)
(1.41421356237310, -3.53553390593274e-41)
>>> log(Rational(3, 10**89)).evalf(chop=True), log(Rational(3, 10**89)).evalf()
(-oo, -203.831460987802)
```

In the second one the factor `1/10**20` is dropped, and the term with it. What
is left is `sqrt(2)`, with 15 digits, for a value of `-3.5e-41`.

sympy-Bela compares only the parts of the result with the threshold, which has the
same size as before. If a part has no correct digit but is too large to drop,
the working precision is raised. The answers above are `1.`, `0`, and
`-203.831460987802`.

The values are compared with mpmath in
[`test_evalf_chop.py`](../../tests/py/core/evalf/test_evalf_chop.py), for 1 to 15
digits, with and without `chop`.

SymPy's `test_evalf_bugs` expects `-oo` for the logarithm of a rational number
near `1e-88`, with `chop=True`. Its value is -202.73255405408219..., which SymPy
gives without `chop`;
[`sympy_adoptions.py`](../../just/reference/sympy_adoptions.py) has that value.
