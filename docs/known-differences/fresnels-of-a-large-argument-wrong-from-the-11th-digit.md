# Large-argument accuracy of `fresnels(2.0e10)`

SymPy 1.14.0 and mpmath 1.3.0:

```python
from sympy import Float, Integer, fresnels
print(fresnels(Float("2.0e+10")))              # 0.499999999987763
print(fresnels(Integer(2 * 10**10)).evalf(15))  # 0.499999999987763
print(fresnels(Float("2.0e+10")).evalf(30))     # 0.499999999987763177333732755869
```

The value is `0.49999999998408450569081046642311162366...`, so SymPy is
wrong from the 11th digit, and the Float argument stays wrong at 30 digits.
Two independent checks agree:

- mpmath's `fresnels(2*10**10)` at 80, 120 and 400 bits agrees to at least
  20 digits. At 53 and 64 bits it gives `0.500000000006424` and
  `0.4999999999840872`.
- The large-argument series `1/2 - cos(pi*z**2/2)/(pi*z) + ...`: here
  `z**2/2 = 2*10**20` is an even integer, so the cosine is exactly 1, and
  `1/2 - 1/(2*10**10*pi)` agrees with the 400-bit value to `3e-53`. That is
  the size of the next term of the series.

The phase `pi*z**2/2` is about `6.3e20`, so reducing it takes about 70 bits
beyond the digits asked for. sympy-Bela adds them for large arguments and gives
`0.49999999998408451`. The correction is recorded in
`tests/py/core/evalf/data/evalf_digits_adoptions.json`.
