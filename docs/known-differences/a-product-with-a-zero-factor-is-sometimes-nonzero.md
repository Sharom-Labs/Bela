# A product with a zero factor is sometimes nonzero

SymPy's own arithmetic can leave an unevaluated product with a zero
factor: `((sqrt(-1/2) + oo + oo)*cos(pi - GoldenRatio))**(-1/2)` evaluates
to `Mul(0, (-cos(GoldenRatio))**(-1/2))`. That product is 0, but in a
fresh process:

```python
>>> import sympy as sp
>>> X = -sp.cos(sp.GoldenRatio)
>>> d = sp.Mul(0, X**sp.Rational(-1, 2), evaluate=False)
>>> d.is_rational, d.is_zero, d.is_even
(None, False, False)  # in 7 of 12 runs; otherwise (True, True, True)
```

`Mul._eval_is_even` takes the numerator `n = 0` from `fraction(self)`,
sees an even integer, and compares the powers of 2 in the denominator with
`trailing(n.p)`. `trailing(0)` is 0, so the test passes and it returns
False: zero is called not even. Whether `is_zero` comes out wrong then
depends on the random order in which `_ask` tries the prerequisite facts
(see bug 1). sympy-Bela skips this rule for a zero numerator.
