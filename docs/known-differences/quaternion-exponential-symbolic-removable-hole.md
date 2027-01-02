# Symbolic quaternion exponential has a hole on the real axis

```python
from sympy import Quaternion, symbols
w, x, y, z = symbols('w x y z')
q = Quaternion(w, x, y, z).exp()
print([v.subs({x: 0, y: 0, z: 0}, simultaneous=True) for v in q.args])
```

Pinned SymPy 1.14.0 produces `[exp(w), nan, nan, nan]`. The quaternion
exponential at `(w, 0, 0, 0)` is `(exp(w), 0, 0, 0)`. Writing the input
as `w + v`, the identity `v*v = -(x*x + y*y + z*z)` splits the power series
into cosine and sinc factors. Replacing sinc by `sin(r)/r` without its
value at zero introduces the hole. Both sympy-Bela interfaces retain sinc.

Replay descriptor: `tests/py/algebras/data/quaternion_exp_symbolic_hole.json`.
