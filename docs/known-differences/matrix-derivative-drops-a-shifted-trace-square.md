# Matrix differentiation drops a shifted trace square

Upstream: SymPy 1.14.0, CPython 3.14; SymPy issue 30527.

The matrix derivative is `ZeroMatrix(3, 3)`, which renders as `0`.
Along the diagonal direction with only the first entry varying, the function
is `(3-t)**2`, so the derivative at the zero matrix in that direction is `-6`.
A zero matrix derivative cannot give that directional derivative.

Save the witness as `trace-witness.py` and run:

```sh
just slots -n 1 -- uv run --no-project --python 3.14 --with sympy==1.14.0 trace-witness.py
```

```python
import sympy as s

assert s.__version__ == "1.14.0", s.__version__
a = s.MatrixSymbol("A", 3, 3)
f = s.trace(s.Identity(3) - a)**2
actual = f.diff(a)
print(f"SymPy {s.__version__}: {actual!r}")
assert actual == s.ZeroMatrix(3, 3)
assert actual[0, 0] == 0
# Along A = diag(t, 0, 0), f = (3-t)**2. Its linear coefficient is -6.
# Use two exact evaluations independently of SymPy to get the linear coefficient.
assert ((3 - 1)**2 - (3 + 1)**2) // 2 == -6
```
