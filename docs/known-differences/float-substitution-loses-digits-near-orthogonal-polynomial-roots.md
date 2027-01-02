# Float substitution loses digits near orthogonal polynomial roots

On SymPy 1.14.0:

```python
from sympy import Float, hermite, legendre

print(legendre(7, Float('0.741531185599394')))  # 1.33226762955019e-15
print(hermite(5, Float('0.958572464613819')))   # -8.52651282912120e-14
```

The values at the stored binary inputs, not the exact decimal literals,
round to `1.68937711943207e-15` and `-8.29346103271985e-14`. Substitute
those dyadic inputs exactly in `(429*x**7 - 693*x**5 + 315*x**3 - 35*x)/16`
and `32*x**5 - 160*x**3 + 120*x`, respectively, to verify the rounding.
Evaluating the terms separately in Float arithmetic loses the significant
digits to cancellation. sympy-Bela evaluates these polynomials exactly at the
stored dyadic point before rounding once. When the exponent makes exact
rational substitution too large, directed arithmetic avoids materializing
that integer and returns a Float only when both bounds round alike. The
independent checks are in `tests/py/functions/special/polynomials/test_orthopoly_evalf.py`.
