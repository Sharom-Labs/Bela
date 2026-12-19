# Printing under `evaluate(False)` shows `2/3**1`

```python
>>> import sympy as sp
>>> with sp.evaluate(False):
...     e = sp.S(2)/3
...     print(e)
2/3**1
>>> print(e)
2/3
```

`StrPrinter._print_Mul` computes `e - 1` to decide whether to print a
denominator's exponent. With evaluation off, `1 - 1` stays an unevaluated
`Add`, which is truthy. Only the printed form is affected.
