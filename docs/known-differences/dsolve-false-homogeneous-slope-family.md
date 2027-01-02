# `dsolve` returns an arbitrary slope that does not solve a homogeneous ODE

Abbasi October 2025 report row 11623 (Kamke). With SymPy 1.14.0, the
candidate is `Eq(y(x), C1*x)`. Direct substitution into the original ODE
gives `C1*(1 + C1**3)*x**4`. The slope is therefore not arbitrary. The
point `x=1, C1=1` has exact residual 2, with no domain restriction that
would exclude it. The sympy-Bela compatibility output is byte-exact here.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
dy = y.diff(x)
ode = (2*x*y**3 - x**4)*dy + 2*x**3*y - y**4
answer = s.dsolve(ode, y)
assert answer == s.Eq(y, s.Symbol("C1")*x)
assert ode.xreplace({y: x, dy: s.S.One}).subs(x, 1) == 2
```

### Additional corpus variants

The same `C1*x` answer recurs in row 5310, for
`x*(x**3-2*y**3)*y' - (2*x**3-y**3)*y = 0`. The signed residual at
`x=C1=1` is −2. Row 5308 swaps the coefficients and returns the same
arbitrary-slope family scaled by `1/(6*(1-sqrt(3)*I))`. Choose
`C1=6*(1-sqrt(3)*I)` so the trial is `y=x`, giving residual 2 at `x=1`.
Both forms match pinned SymPy in `str` and `srepr`.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x, C1 = s.symbols("x C1")
y = s.Function("y")(x)
d = y.diff(x)
k = 6*(1-s.sqrt(3)*s.I)
for ode, constant, expected in [
    (x*(2*x**3-y**3)*d - (x**3-2*y**3)*y, k, 2),
    (x*(x**3-2*y**3)*d - (2*x**3-y**3)*y, 1, -2),
]:
    answer = s.dsolve(ode, y)
    assert s.simplify(answer.rhs.subs(C1, constant)) == x
    assert ode.xreplace({y: x, d: s.S.One}).subs(x, 1) == expected
```

Row 7043 repeats the input and output of row 11623; the same pinned
witness applies without any change of constants.
