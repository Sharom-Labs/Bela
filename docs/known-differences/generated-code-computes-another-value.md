# Generated code computes another value

Verified on SymPy 1.14.0:

```python
from math import fmod

from sympy import Float, Mod, Symbol, ccode, frac, pycode, rust_code

x, y = Symbol("x"), Symbol("y")
assert ccode(Mod(x, 3)) == "fmod(x, 3)"
assert Mod(-1, 3) == 2 and fmod(-1, 3) == -1

code = pycode(2 * frac(x) + frac(y) ** 2)
assert code == "2*x % 1 + y % 1**2"
assert eval(code, {"x": 0.75, "y": 0.5}) == 1.0
assert 2 * 0.75 + 0.5**2 == 1.75

assert rust_code(Float(-2.0) ** x) == "-2.0_f64.powf(x)"
```

- The remainder in C and C++ has the sign of the dividend, and `Mod` that of the
  divisor. The code here is `fmod(fmod(x, 3) + 3, 3)`. Where both are known to
  be nonnegative integers, `%` stays.
- `%` binds no tighter than `*` in Python, and less than `**`. The code here is
  `2*(x % 1) + (y % 1)**2`.
- A method call binds tighter than a minus sign in Rust: `-2.0_f64.powf(x)` is
  `-(2.0_f64.powf(x))`. The code here is `(-2.0_f64).powf(x)`.

Regression: `tests/py/printing/test_code_printers.py::test_printer`.
