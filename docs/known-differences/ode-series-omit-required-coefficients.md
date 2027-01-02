# ODE series omit required coefficients below the advertised order

SymPy 1.14.0 advertises `O(x**6)` for the following jets but omits a
nonzero term of degree below six. The errors are detectable by substituting
the displayed polynomial (with `Order` removed) into the original equation:

| Equation | Upstream component, with the corresponding constant set to 1 | First nonzero residual | Missing term |
| --- | --- | --- | --- |
| `y'' + y = 0` (ordinary-series doctest) | `x - x**3/6` | `-x**3/6` | `x**5/120` |
| `4*x**2*y'' - 8*x**2*y' + (4*x**2 + 1)*y = 0` | `sqrt(x)*(1 + x + x**2/2 + x**3/6 + x**4/24)` | `-5*x**(11/2)/6` | `x**(11/2)/120` |
| `x**2*y'' + x*y' + (x**2 - 1/4)*y = 0` | `(1 - x**2/2 + x**4/24)/sqrt(x)` | `x**(11/2)/24` | `-x**(11/2)/720` |

The last two checks use the positive real chart. The ordinary equation
lowers the order of the tail by two, so the residual must vanish below
degree four. The regular-singular operators preserve the tail's order,
so their residuals must vanish below degree six. Adding the indicated terms
cancels the residuals through those cutoffs; no change of notation or labels
for the constants can cancel the missing coefficients.

The existing ODE doctest and upstream suite guard remain enabled.
`just/reference/sympy_adoptions.py` updates only the exact expected outputs
for the reviewed examples and rejects upstream expectation drift.

The upstream `test_series` also explicitly flags its nonzero-centre
example as incorrect. For `y' = sin(x*y)`, `y(2) = 2`, differentiating
the ODE gives `y'(2) = sin(4)` and `y''(2) = (2 + 2*sin(4))*cos(4)`.
The displayed polynomial therefore has the right coefficients, but its
remainder must be `O((x - 2)**3, (x, 2))`. The pinned `O(x**3)` is not
small at the expansion point and does not express a third-order jet there.
The guard retains the equality assertion with the corrected local remainder.

## Ordinary-series suite witnesses

For `y'' + x*y' + y = 0`, the recurrence is `a[n+2] = -a[n]/(n+2)`.
With initial slope `a[1]`, it gives `a[5] = a[1]/15`; omitting that term
leaves `-4*a[1]*x**3/3`. For `y'' + y' - x*y = 0`, the coefficient of
`x**3` in the residual is `20*a[5] + 4*a[4] - a[2]`. The lower-order
recurrence gives `a[5] = (a[0] - 4*a[1])/120`. Both jets require those
fifth-degree terms to annihilate the residual below `O(x**4)`. The
adopted assertions compare the expanded jets, so different grouping of
otherwise identical terms is immaterial.

## Ordinary series at a point other than zero

`test_2nd_power_series_ordinary` expects for `y'' - x*y = 0` at `x0 = -2`,
with `t = x + 2`,

```text
C2*(1 - t**2 + t**3/6 + t**4/6) + C1*(t - t**3/3 + t**4/12) + O(x**6)
```

The recurrence is `(n + 2)*(n + 1)*a[n+2] = a[n-1] - 2*a[n]`, so
`a[5] = (a[2] - 2*a[3])/20 = -a[0]/15 + a[1]/30`. Without that term, the
equation leaves `(4*C2/3 - 2*C1/3)*t**3`. The remainder is
`O(t**6, (x, -2))`, as `O(x**6)` is not small at `x = -2`; the test has a
FIXME about it. The adopted assertion states both.

This is general. For other equations at such a point, SymPy 1.14.0 has wrong
coefficients, or an answer with its internal `r(3)`, and also at zero if a
coefficient has a function such as `exp(x)`. sympy-Bela computes the coefficients one
after another from the Taylor series of `p`, `q`, and `r` in
`p*y'' + q*y' + r*y = 0`. Where SymPy's series is the same, its form is kept.

`test_issue_22523` has such a series at zero, for
`4.0*N*sqrt(N - 1)*rho + (4*s**2*(N - 1) + (N - 2*s*(N - 1))**2)*rho'' = 0`.
Its expected answer has no term with `s**5` under `O(s**6)`: with `N = 3`,
`C1 = 2`, and `C2 = 3`, the equation leaves about `210.9*s**3`. The adopted
assertion puts the answer into the equation.

## Constant-coefficient corpus witnesses

Abbasi report rows 410–412 reproduce the ordinary defect for
`y'' - a*y = 0` with `a = 1, 4, -9`. Both SymPy 1.14.0 and the
Bela compatibility `dsolve` return the same printed expression and
`srepr` for each row. With `C1 = 1, C2 = 0`, the returned polynomial is
`x + a*x**3/6`; the missing coefficient is `a**2/120` at degree five.
The omitted term leaves `-a**2*x**3/6` below the required residual
cutoff of four. This is not just a choice of integration constants:
`C1` is the free initial slope.

Pinned minimal check (`sympy==1.14.0`, `SYMPY_GROUND_TYPES=flint`):

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
for a in (1, 4, -9):
    jet = s.dsolve(y.diff(x, 2) - a*y, y,
                   hint="2nd_power_series_ordinary", x0=0, n=6).rhs
    assert jet.getO() == s.O(x**6)
    p = jet.removeO().subs({"C1": 1, "C2": 0})
    assert (p.diff(x, 2) - a*p).expand() == -s.Rational(a**2, 6)*x**3
```

The same cutoff check catches a different error in the default answer to
`y'' - (1 + 2*tan(x)**2)*y = 0` (row 12319). With `C1 = 0, C2 = 1`,
both pinned SymPy and Bela compatibility return a jet whose expansion is
`1 + x**2/2 + 25*x**4/24 + O(x**6)`. Its residual is `10*x**2 + O(x**4)`.
The even coefficient at degree four must be `5/24`, not `25/24`.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
a = 1 + 2*s.tan(x)**2
jet = s.dsolve(y.diff(x, 2) - a*y, y).rhs
assert jet.getO() == s.O(x**6)
p = jet.removeO().subs({"C1": 0, "C2": 1})
assert (p.diff(x, 2) - a*p).series(x, 0, 4).removeO() == 10*x**2
```

## Kamke ordinary-series witnesses

These are all 13 formal refutations from the Kamke campaign in issue #12.
SymPy 1.14.0 returned the same printed answer and `srepr` as Bela for each
input. Each equation is written as a residual equal to zero; `y1` and `y2`
stand for the first and second derivatives. Use `dsolve(residual, y)`
with no explicit hint. The returned tail is `O(x**6)` for each row. After
setting `C1 = 1, C2 = 2` and removing the tail, the table gives the first
nonzero coefficient below the required residual cutoff of degree four.
The leading ODE coefficient at zero is nonzero in every row, so no tail
term can affect these coefficients.

| Row | Input residual | First nonzero residual term |
| ---: | --- | --- |
| 12319 | `y2 - (1 + 2*tan(x)**2)*y` | `20*x**2` |
| 12324 | `y2 - y1 + exp(2*x)*y` | `-8*x` |
| 12329 | `y2 + x*y1 + y` | `-4*x**3/3` |
| 12333 | `y2 - x*y1 + 2*y` | `x**3/6` |
| 12335 | `y2 - x*y1 + (x - 1)*y` | `x**3` |
| 12348 | `y2 - x**2*(x + 1)*y1 + x*(x**4 - 2)*y` | `16/5` |
| 12357 | `y2 + tan(x)*y1 - cos(x)**2*y` | `-2*x` |
| 12369 | `4*y2 + 4*tan(x)*y1 - (5*tan(x)**2 + 2)*y` | `-8*x` |
| 12410 | `(x - 3)*y2 - (4*x - 9)*y1 + (3*x - 6)*y` | `-151*x**3/18` |
| 12414 | `(2*x - 1)*y2 - (3*x - 4)*y1 + (x - 3)*y` | `-149*x**3` |
| 12541 | `(x + 1)**2*y2 + (x**2 + x - 1)*y1 - (x + 2)*y` | `-19*x**3/6` |
| 12543 | `(x**2 + 3*x + 4)*y2 + (x**2 + x + 1)*y1 - (2*x + 3)*y` | `-x**3/6` |
| 12689 | `y2 - y/(exp(x) + 1)` | `-x` |

To reproduce any row, use the two expressions in its table entry as
`input_residual` and `expected_term` in this pinned check:

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
y1, y2 = y.diff(x), y.diff(x, 2)
exp, tan, cos = s.exp, s.tan, s.cos
input_residual = y2 - y/(exp(x) + 1)  # row 12689
expected_term = -x
jet = s.dsolve(input_residual, y).rhs
assert jet.getO() == s.O(x**6)
p = jet.removeO().subs({"C1": 1, "C2": 2})
residual = input_residual.xreplace({y: p, y1: p.diff(x), y2: p.diff(x, 2)})
assert residual.series(x, 0, 4).removeO().as_leading_term(x) == expected_term
```

## Other ordinary-series and initial-condition witnesses

The 48 occurrences below from the other books in the Abbasi report all
have byte-identical SymPy 1.14.0 and Bela compatibility returns.
Repeated input occurrences are grouped. The same `y1`, `y2` notation
applies; `ordinary` means `hint="2nd_power_series_ordinary", x0=0, n=6`,
while `default` leaves the hint and series options unspecified. Where
present, the initial data are `(y(0), y'(0))` and must be passed as `ics`.
Fix `C1 = 1` and use the displayed `C2`. A condition counterexample
measures the returned polynomial’s value or slope minus the prescribed
datum. The other counterexamples are the first nonzero term of the exact
substitution residual below degree four, as in the Kamke table.

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 267, 931 | `(x + 1)*y2 - (x + 2)*y1 + y` | default | — | 1 | ODE | `-x**3/6` |
| 410, 1052 | `-y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 411, 1053 | `-4*y + y2` | ordinary | — | 2 | ODE | `-8*x**3/3` |
| 412, 1054 | `9*y + y2` | ordinary | — | 2 | ODE | `-27*x**3/2` |
| 418, 1060 | `4*y + y2` | ordinary | (0, 3) | 2 | value | `2` |
| 419, 1061 | `-4*y + y2` | ordinary | (2, 0) | 2 | slope | `1` |
| 420, 1062 | `y - 2*y1 + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 421, 1063 | `-2*y + y1 + y2` | ordinary | (1, -2) | 2 | value | `1` |
| 423 | `-y - y1 + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 426, 1066 | `4*x*y1 + (x**2 - 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `20*x**3` |
| 427, 1067 | `4*x*y1 + (x**2 + 2)*y2 + 2*y` | ordinary | — | 2 | ODE | `-10*x**3` |
| 428, 1068 | `x*y1 + y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 429, 1069 | `6*x*y1 + (x**2 + 1)*y2 + 4*y` | ordinary | — | 2 | ODE | `-140*x**3/3` |
| 430 | `2*x*y1 + (x**2 - 3)*y2` | ordinary | — | 2 | ODE | `8*x**3/3` |
| 432, 1072 | `-7*x*y1 + (x**2 + 3)*y2 + 16*y` | ordinary | — | 2 | ODE | `-x**3/2` |
| 433, 1073 | `-x*y1 + (2 - x**2)*y2 + 16*y` | ordinary | — | 2 | ODE | `-35*x**3/4` |
| 434, 1074 | `8*x*y1 + (x**2 - 1)*y2 + 12*y` | ordinary | — | 2 | ODE | `140*x**3` |
| 435, 1075 | `x*y1 - 4*y + 3*y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 436, 1076 | `-2*x*y1 + 10*y + 5*y2` | ordinary | — | 2 | ODE | `-16*x**3/15` |
| 442, 1082 | `x*y1 - 2*y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 448, 1088 | `(x + 1)*y + y2` | ordinary | — | 2 | ODE | `-3*x**3/2` |
| 453, 1093 | `y*exp(-x) + y2` | ordinary | — | 2 | ODE | `4*x` |
| 454, 1094 | `y + cos(x)*y2` | ordinary | — | 2 | ODE | `-5*x**2` |
| 466 | `(1 - x)**2*y2 + (2*x - 2)*y1 + y` | ordinary | — | 2 | ODE | `35*x**3/2` |
| 469 | `(x - 2)*y1 + (x + 2)*y + (x**2 - 4)*y2` | ordinary | — | 2 | ODE | `11*x**3/6` |
| 471 | `(x - 2)**2*y2 + (x + 2)*y - (x**2 - 4)*y1` | ordinary | — | 2 | ODE | `-5*x**3/3` |
| 1070 | `2*x*y1 + (x**2 + 1)*y2` | ordinary | — | 2 | ODE | `-8*x**3` |

For example, row 418 is an IVP for `y'' + 4*y = 0` with zero initial
value and slope 3. The returned family has free initial value `C2` and
free slope `C1`. Specializing its returned value at `C2 = 2` refutes
`y(0) = 0` directly; this witness does not depend on using an ODE
coefficient outside the IVP’s specified data.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
f = s.Function("y")
y = f(x)
jet = s.dsolve(y.diff(x, 2) + 4*y, y, hint="2nd_power_series_ordinary",
               x0=0, n=6, ics={f(0): 0, y.diff(x).subs(x, 0): 3}).rhs
assert jet.getO() == s.O(x**6)
p = jet.removeO().subs({"C1": 1, "C2": 2})
assert p.subs(x, 0) == 2
```

### Additional series cases

The next 65 ordinary-series refutations are also byte-identical between
Bela and pinned SymPy. Use the same reproduction procedure and notation
as above.

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 1301 | `x*y1 + y*exp(-x**2) + y2` | default | — | 2 | ODE | `10*x**2` |
| 1324, 1750 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 1361 | `-y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 1362 | `-x*y1 - y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 1364 | `(1 - x)*y2 + y` | ordinary | — | 2 | ODE | `3*x**3/2` |
| 1365 | `-x*y1 + (x**2 + 2)*y2 + 4*y` | ordinary | — | 2 | ODE | `-7*x**3/4` |
| 1366, 1863 | `x*y1 + 2*y + y2` | ordinary | — | 2 | ODE | `-5*x**3/2` |
| 1368 | `(4 - x**2)*y2 + 2*y` | ordinary | — | 2 | ODE | `x**3/3` |
| 1369 | `-3*x*y1 + (3 - x**2)*y2 - y` | ordinary | — | 2 | ODE | `-32*x**3/9` |
| 1370 | `x*y1 + (1 - x)*y2 - y` | ordinary | — | 2 | ODE | `-x**3/3` |
| 1371 | `x*y1 + 3*y + 2*y2` | ordinary | — | 2 | ODE | `-2*x**3` |
| 1372 | `-x*y1 - y + y2` | ordinary | (2, 1) | 2 | ODE | `-4*x**3/3` |
| 1373 | `-x*y1 + (x**2 + 2)*y2 + 4*y` | ordinary | (-1, 3) | 2 | value | `3` |
| 1374 | `x*y1 + 2*y + y2` | ordinary | (4, -1) | 2 | value | `-2` |
| 1375 | `x*y1 + (1 - x)*y2 - y` | ordinary | (-3, 2) | 2 | value | `5` |
| 1377 | `-x*y1 - y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 1378 | `-x*y1 + (x**2 + 2)*y2 + 4*y` | ordinary | (1, 0) | 2 | value | `1` |
| 1379 | `x*y1 + 2*y + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 1380 | `x*y1 + (4 - x**2)*y2 + 2*y` | ordinary | (0, 1) | 2 | value | `2` |
| 1382 | `x*y1 + (1 - x)*y2 - 2*y` | ordinary | (0, 1) | 2 | value | `2` |
| 1383 | `x*y1 + y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 1384 | `y*cos(x) + sin(x)*y1 + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 1387 | `6*x*y + 4*y1 + y2` | ordinary | — | 2 | ODE | `-92*x**3/3` |
| 1389 | `x*y1 + (x**2 - 2*x - 3)*y2 + 4*y` | ordinary | — | 2 | ODE | `-15*x**3/2` |
| 1392 | `4*x*y1 + (x**3 + 1)*y2 + y` | ordinary | — | 2 | ODE | `-77*x**3/6` |
| 1753 | `(3*x - 1)*y2 - (3*x + 2)*y1 + (6*x - 8)*y` | default | — | 2 | ODE | `1337*x**3/6` |
| 1754 | `4*x*y1 + (x**2 - 4)*y2 + 2*y` | default | — | 2 | ODE | `5*x**3` |
| 1755 | `(2*x + 1)*y2 - (4*x + 4)*y - (4*x**2 - 2)*y1` | default | — | 2 | ODE | `364*x**3/3` |
| 1840 | `x*y1 + (x + 2)*y2 + 3*y` | ordinary | — | 2 | ODE | `7*x**3/2` |
| 1841 | `3*x**2*y1 + (3*x**2 + 1)*y2 - 2*y` | ordinary | — | 2 | ODE | `52*x**3/3` |
| 1842 | `(2 - 3*x)*y1 + (2*x**2 + 1)*y2 + 4*y` | ordinary | — | 2 | ODE | `97*x**3/6` |
| 1843 | `(2 - x)*y1 + (x**2 + 1)*y2 + 3*y` | ordinary | — | 2 | ODE | `38*x**3/3` |
| 1844 | `-2*x*y1 + (3*x**2 + 1)*y2 + 4*y` | ordinary | — | 2 | ODE | `-16*x**3/3` |
| 1855 | `6*x*y1 + (x**2 + 1)*y2 + 6*y` | ordinary | — | 2 | ODE | `-60*x**3` |
| 1857 | `-8*x*y1 + (x**2 + 1)*y2 + 20*y` | ordinary | — | 2 | ODE | `-4*x**3` |
| 1858 | `-8*x*y1 + (1 - x**2)*y2 - 12*y` | ordinary | — | 2 | ODE | `-140*x**3` |
| 1859 | `7*x*y1 + (2*x**2 + 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `-105*x**3/2` |
| 1860 | `2*x*y1 + (x**2 + 1)*y2 + y/4` | ordinary | — | 2 | ODE | `-147*x**3/32` |
| 1861 | `-5*x*y1 + (1 - x**2)*y2 - 4*y` | ordinary | — | 2 | ODE | `-75*x**3/2` |
| 1862 | `-10*x*y1 + (x**2 + 1)*y2 + 28*y` | ordinary | — | 2 | ODE | `-12*x**3` |
| 1864 | `2*x*y1 + 3*y + y2` | ordinary | — | 2 | ODE | `-15*x**3/2` |
| 1865 | `x*y1 + (x**2 + 1)*y2 + y` | ordinary | (2, -1) | 2 | slope | `2` |
| 1866 | `-9*x*y1 + (2*x**2 + 1)*y2 - 6*y` | ordinary | (1, -1) | 2 | value | `1` |
| 1867 | `(8*x**2 + 1)*y2 + 2*y` | ordinary | (2, -1) | 2 | slope | `2` |
| 1879 | `4*x*y1 + (x**2 + 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `-20*x**3` |
| 1892 | `x*y1 + (3*x + 1)*y2 + 2*y` | ordinary | (2, -3) | 2 | slope | `4` |
| 1893 | `(8*x + 2)*y1 + (2*x**2 + x + 1)*y2 + 4*y` | ordinary | (-1, 2) | 2 | value | `3` |
| 1894 | `(1 - 2*x**2)*y2 + (2 - 6*x)*y1 - 2*y` | ordinary | (1, 0) | 2 | value | `1` |
| 1895 | `(15*x + 2)*y1 + (3*x**2 + x + 1)*y2 + 12*y` | ordinary | (0, 1) | 2 | value | `2` |
| 1896 | `(x + 1)*y1 + (x + 2)*y2 + 3*y` | ordinary | (4, 3) | 2 | value | `-2` |
| 1897 | `(4*x + 6)*y1 + (x**2 + 3*x + 3)*y2 + 2*y` | ordinary | (7, 3) | 2 | value | `-5` |
| 1898 | `(x + 2)*y1 + (x + 4)*y2 + 2*y` | ordinary | (2, 5) | 2 | slope | `-4` |
| 1907 | `(4*x + 2)*y2 - (4*x + 6)*y - 4*y1` | ordinary | (2, -7) | 2 | slope | `8` |
| 1918 | `(8*x + 6)*y1 + (2*x**2 + 3*x + 1)*y2 + 4*y` | ordinary | — | 2 | ODE | `-1820*x**3` |
| 1919 | `(24*x - 10)*y1 + (6*x**2 - 5*x + 1)*y2 + 12*y` | ordinary | — | 2 | ODE | `11380*x**3` |
| 1920 | `(16*x - 8)*y1 + (4*x**2 - 4*x + 1)*y2 + 8*y` | ordinary | — | 2 | ODE | `3520*x**3` |
| 1921 | `(4*x + 8)*y1 + (x**2 + 4*x + 4)*y2 + 2*y` | ordinary | — | 2 | ODE | `-45*x**3` |
| 1922 | `(12*x + 16)*y1 + (3*x**2 + 8*x + 4)*y2 + 6*y` | ordinary | — | 2 | ODE | `-1205*x**3` |
| 1932 | `x**2*y1 + (x + 1)*y2 + (2*x + 1)*y` | ordinary | (-2, 3) | 2 | value | `4` |
| 1933 | `(x**2 + 2*x + 1)*y1 + 2*y + y2` | ordinary | (2, 3) | 2 | slope | `-2` |
| 1934 | `x*y + (x**2 + 1)*y2 + (x**2 + 2)*y1` | ordinary | (-3, 5) | 2 | value | `5` |
| 1937 | `(2 - x**2)*y1 + (x + 1)*y + (3*x**2 + 2*x + 1)*y2` | ordinary | (1, -2) | 2 | value | `1` |
| 1939 | `(1 - x)*y + (x**2 + 2*x + 1)*y2` | ordinary | (2, -1) | 2 | slope | `2` |

### Default IVP dispatch: pinned residuals on rows 1742 and 1788

Both solvers return wrong sixth-order jets for these default-hint IVPs.
In addition, the measured Bela compatibility build dropped the initial
conditions, while pinned SymPy applied them and still had a nonzero ODE
residual. With the explicit ordinary hint, both solvers instead leave
the constants free. Do not conflate applying the initial data with
fixing the recurrence.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
f = s.Function("y")
y = f(x)
dy, d2y = y.diff(x), y.diff(x, 2)
cases = [
    ((x**2 - 1)*d2y + 4*x*dy + 2*y, (-5, 1), 20*x**3),
    ((3*x - 1)*d2y - (3*x + 2)*dy - (6*x - 8)*y, (2, 3), 59*x**3/6),
]
for ode, (value, slope), expected in cases:
    p = s.dsolve(ode, y, ics={f(0): value, dy.subs(x, 0): slope}).rhs
    assert p.getO() == s.O(x**6)
    p = p.removeO()
    assert (p.subs(x, 0), p.diff(x).subs(x, 0)) == (value, slope)
    residual = ode.xreplace({y: p, dy: p.diff(x), d2y: p.diff(x, 2)})
    assert residual.series(x, 0, 4).removeO() == expected
```

More repeated occurrences of `y'' + x*y' + y = 0` are rows 2363, 2413,
Rows 2413 and 2611 have no initial data: specialize the returned 6th-order
jet to `C1=1, C2=0` for residual `-4*x**3/3`. Rows 2363 and 2544 prescribe
`y(0)=0, y'(0)=1`: pinned default `dsolve` applies that data but returns
the same wrong odd polynomial `x - x**3/3`. The measured Bela default
returned the unconstrained family, even for the IVP. This is another
witness for the default data dispatch distinction described above.

These other repeats in the same corpus match pinned SymPy byte-for-byte.
They use the default hint and no initial conditions. At `C1=1, C2=2`,
with the `O(x**6)` tail removed:

| Rows | Input residual | First nonzero residual term before degree 4 |
| --- | --- | --- |
| 2426, 2623 | `(1 - x)*y2 + x*y1 + y` | `-5*x**3/3` |
| 2427, 2624 | `y2 + y1 + x*y` | `-2*x**3/3` |
| 2428, 2625 | `y2 + x*y1 + exp(x)*y` | `-4*x` |
| 2429, 2626 | `y2 + y1 + exp(x)*y` | `-4*x` |
| 2430, 2627 | `y2 + y1 + exp(-x)*y` | `4*x` |

### Leaked recurrence placeholder (rows 2398 and 2578)

For `(2*x+1)*y'' - (4*x+4)*y' + 4*y = 0`, pinned SymPy 1.14.0
returns a sixth-order jet containing the unresolved function application
`r(3)` in the degree-four and degree-five terms. It is not the same
expression as the measured Bela result. At `C1=1, C2=2`, the pinned jet
has residual `-8` at `x=0`, regardless of the value of `r(3)` (terms of
those degrees cannot contribute to the constant after two derivatives).
The same specialization of the Bela jet has a different first wrong
term, `16*x**3/3`. This mismatch concerns general recurrence elimination,
not just whether the solver applies the initial data.

```python
import sympy as s

assert s.__version__ == "1.14.0"
x = s.Symbol("x")
y = s.Function("y")(x)
dy, d2y = y.diff(x), y.diff(x, 2)
ode = (2*x + 1)*d2y - (4*x + 4)*dy + 4*y
jet = s.dsolve(ode, y).rhs
assert jet.getO() == s.O(x**6)
assert jet.has(s.Function("r")(3))
p = jet.removeO().subs({"C1": 1, "C2": 2})
r = ode.xreplace({y: p, dy: p.diff(x), d2y: p.diff(x, 2)})
assert r.subs(x, 0) == -8
```

### Further ordinary-hint witnesses

These returns also match pinned SymPy 1.14.0 in both printed expression
and `srepr`. Use the ordinary-series reproduction procedure above.

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 3504 | `(2*x - 2)*y1 + 4*y + y2` | ordinary | — | 2 | ODE | `-34*x**3` |
| 3507, 3988 | `-2*x*y1 - 2*y + y2` | ordinary | — | 2 | ODE | `-16*x**3/3` |
| 3510 | `(x**2 + 5*x + 6)*y2 + 2*y` | ordinary | — | 2 | ODE | `13*x**3/27` |
| 3511 | `(x**2 + 5*x + 7)*y2 + 2*y` | ordinary | — | 2 | ODE | `186*x**3/343` |
| 3986 | `-y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 3987 | `2*x*y1 + 4*y + y2` | ordinary | — | 2 | ODE | `-10*x**3` |
| 3991 | `x*y1 + 3*y + y2` | ordinary | — | 2 | ODE | `-4*x**3` |
| 3994 | `-3*x*y1 + (x**2 - 3)*y2 - 5*y` | ordinary | — | 2 | ODE | `32*x**3/9` |
| 3995 | `4*x*y1 + (x**2 + 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `-20*x**3` |
| 3996 | `-20*x*y1 + (1 - 4*x**2)*y2 - 16*y` | ordinary | — | 2 | ODE | `-600*x**3` |
| 3998 | `4*x*y + 2*y1 + y2` | ordinary | — | 2 | ODE | `-4*x**3` |
| 3999 | `x*y1 + (x + 2)*y + y2` | ordinary | — | 2 | ODE | `-37*x**3/6` |
| 4000 | `-y*exp(x) + y2` | ordinary | — | 2 | ODE | `4*x` |
| 4002 | `7*x*y1 + (2*x**2 + 1)*y2 + 2*y` | ordinary | (0, 1) | 2 | value | `2` |
| 4003 | `x*y1 + 4*y + 4*y2` | ordinary | (1, 0) | 2 | value | `1` |
| 4065 | `-6*x*y1 + (1 - x**2)*y2 - 4*y` | ordinary | — | 2 | ODE | `-140*x**3/3` |
| 4070 | `(4*x**2 + 1)*y2 - 8*y` | ordinary | — | 2 | ODE | `64*x**3/3` |

### Further repeats of ordinary-hint cases

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 4589 | `4*x*y1 + (x**2 + 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `-20*x**3` |
| 4591 | `(1 - x**2)*y2 + y` | ordinary | — | 2 | ODE | `5*x**3/6` |
| 4594 | `(4*x - 1)*y1 + (x**2 - 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `9*x**3/2` |
| 4595 | `(cos(x) + 1)*y + y2` | ordinary | — | 2 | ODE | `5*x**2` |
| 4596 | `y*cos(x) + sin(x)*y1 + y2` | ordinary | — | 2 | ODE | `-2*x` |

### Still more matched ordinary-series witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 5763 | `(-2*tan(x)**2 - 1)*y + y2` | default | — | 2 | ODE | `20*x**2` |
| 5772 | `x*y - y1 + y2` | default | — | 2 | ODE | `x**3` |
| 5821 | `x*y1 + y + y2` | default | — | 2 | ODE | `-4*x**3/3` |
| 5823 | `-x*y1 + 2*y + y2` | default | — | 2 | ODE | `x**3/6` |
| 5826 | `-x*y1 + (x - 1)*y + y2` | default | — | 2 | ODE | `x**3` |
| 5828 | `2*x*y1 - 8*y + y2` | default | — | 2 | ODE | `-2*x**3` |
| 5873 | `-y + 2*tan(x)*y1 + y2` | default | — | 2 | ODE | `-4*x` |
| 5875 | `3*y + 2*tan(x)*y1 + y2` | default | — | 2 | ODE | `-4*x` |
| 5880 | `(-2*exp(x) - 1)*y1 + y*exp(2*x) + y2` | default | — | 2 | ODE | `-4*x` |
| 5939 | `x*y1 + (1 - x)*y2 - y` | default | — | 2 | ODE | `-x**3/3` |
| 5941 | `(3 - x)*y2 + (6 - 3*x)*y - (9 - 4*x)*y1` | default | — | 2 | ODE | `151*x**3/18` |
| 5949 | `(1 - 2*x)*y2 - (x + 2)*y1 - y` | default | — | 2 | ODE | `-172*x**3` |
| 5950 | `(1 - 2*x)*y2 + (3 - x)*y - (4 - 3*x)*y1` | default | — | 2 | ODE | `149*x**3` |
| 6131 | `(-x - 2)*y + (x + 1)**2*y2 - (-x**2 - x + 1)*y1` | default | — | 2 | ODE | `-19*x**3/6` |
| 6133 | `(-2*x - 3)*y + (x**2 + x + 1)*y1 + (x**2 + 3*x + 4)*y2` | default | — | 2 | ODE | `-x**3/6` |
| 6180 | `(2*x + 1)**2*y2 - (4*x + 2)*y1 - 12*y` | default | — | 2 | ODE | `880*x**3` |

### Additional matched sixth-order returns

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 7377 | `4*y + y2` | ordinary | — | 2 | ODE | `-8*x**3/3` |
| 7379 | `-y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 7381, 7647 | `y - 2*y1 + y2` | ordinary | — | 2 | ODE | `x**3/2` |
| 7633 | `-x**2*y1 + (x + 1)*y2 + 3*y` | ordinary | — | 2 | ODE | `29*x**3/2` |
| 7635 | `(x**2 - 2)*y2 + y*sin(x) + 2*y1` | ordinary | — | 2 | ODE | `-4*x` |
| 7637 | `(2 - x)*y + (x + 1)*y1 + (x**2 - x - 2)*y2` | ordinary | — | 2 | ODE | `-29*x**3/12` |
| 7640 | `2*x*y - (x**2 - 1)*y1 + exp(x)*y2` | ordinary | — | 2 | ODE | `2*x` |
| 7645 | `(x**2 + 1)*y2 + y` | ordinary | — | 2 | ODE | `-7*x**3/6` |
| 7646 | `(x - 1)*y1 + y + y2` | ordinary | — | 2 | ODE | `-2*x**3` |
| 7648 | `-x**2*y1 + y + y2` | ordinary | — | 2 | ODE | `11*x**3/6` |
| 7649 | `-x*y1 + (2*x - 3)*y2 + y` | ordinary | — | 2 | ODE | `2*x**3/9` |
| 7653 | `-3*x*y1 + (x**2 - 5*x + 6)*y2 - y` | ordinary | — | 2 | ODE | `-142*x**3/27` |
| 7664 | `(x**2 + 1)*y2 + y - exp(x)*y1` | ordinary | (1, 1) | 2 | value | `1` |
| 7665 | `x*y1 + y*exp(x) + y2` | ordinary | (1, -1) | 2 | value | `1` |
| 7666 | `y*cos(x) - exp(2*x)*y1 + y2` | ordinary | (-1, 1) | 2 | value | `3` |
| 7849 | `-2*x*y1 - 2*y + y2` | ordinary | — | 2 | ODE | `-16*x**3/3` |
| 7851 | `-x**2*y1 - y + y2` | ordinary | — | 2 | ODE | `-13*x**3/6` |
| 7861 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 8046 | `-10*y - 2*tan(x)*y1 + y2` | default | — | 2 | ODE | `4*x` |

### Further pinned ordinary-series and IVP witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 8109 | `(x - 2)*(x - 1)*y2 + (4*x - 6)*y1 + 2*y` | ordinary | (2, 1) | 2 | ODE | `-5*x**3/2` |
| 8110 | `-2*x*y1 + 8*y + y2` | ordinary | (4, 0) | 2 | value | `-2` |
| 8111 | `-2*x*y1 + 8*y + y2` | ordinary | (0, 4) | 2 | value | `2` |
| 8113 | `(1 - x)*y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 8116 | `(exp(x) - 1)*y + y2` | ordinary | — | 2 | ODE | `-4*x` |
| 8126 | `-x*y1 + (x - 1)*y2 + y` | ordinary | — | 2 | ODE | `x**3/3` |
| 8139 | `(x**2 + 1)*y2 + y` | ordinary | — | 2 | ODE | `-7*x**3/6` |
| 8154, 8565, 8580, 8977 | `y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 8158 | `-y*sin(x) + cos(x)*y2` | ordinary | — | 2 | ODE | `4*x` |
| 8487 | `2*x*y1 + (x**2 - 25)*y2 + y` | ordinary | — | 2 | ODE | `13*x**3/50` |
| 8489 | `x*y1 + (x**2 - 2*x + 10)*y2 - 4*y` | ordinary | — | 2 | ODE | `299*x**3/1500` |
| 8493 | `-2*x*y1 + y + y2` | ordinary | — | 2 | ODE | `-5*x**3/6` |
| 8494 | `-x*y1 + 2*y + y2` | ordinary | — | 2 | ODE | `x**3/6` |
| 8496 | `2*x*y1 + 2*y + y2` | ordinary | — | 2 | ODE | `-16*x**3/3` |
| 8498 | `x*y1 + (x + 2)*y2 - y` | ordinary | — | 2 | ODE | `-x**3/6` |
| 8499 | `(-x - 1)*y1 - y + y2` | ordinary | — | 2 | ODE | `-17*x**3/3` |
| 8501 | `3*x*y1 + (x**2 + 2)*y2 - y` | ordinary | — | 2 | ODE | `-7*x**3/3` |
| 8503 | `-x*y1 + (x - 1)*y2 + y` | ordinary | (-2, 6) | 2 | value | `4` |
| 8504 | `(x - 2)*y1 + (x + 1)*y2 + y` | ordinary | (2, -1) | 2 | slope | `2` |
| 8505 | `-2*x*y1 + 8*y + y2` | ordinary | (3, 0) | 2 | value | `-1` |
| 8506 | `2*x*y1 + (x**2 + 1)*y2` | ordinary | (0, 1) | 2 | value | `1` |
| 8507 | `y*sin(x) + y2` | ordinary | — | 2 | ODE | `-4*x` |
| 8508 | `-y + exp(x)*y1 + y2` | ordinary | — | 2 | ODE | `-2*x` |
| 8509 | `x*y1 + y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 8516 | `(x - 2)*y + (x + 3)*y1 + (x**2 + x - 6)*y2` | ordinary | — | 2 | ODE | `11*x**3/36` |
| 8570 | `-x*y1 - y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 8571 | `(x - 1)*y2 + 3*y` | ordinary | — | 2 | ODE | `45*x**3/2` |
| 8574 | `y + cos(x)*y2` | ordinary | — | 2 | ODE | `-5*x**2` |
| 8575 | `x*y1 + 2*y + y2` | ordinary | (3, -2) | 2 | value | `-1` |
| 8576 | `(x + 2)*y2 + 3*y` | ordinary | (0, 1) | 2 | value | `2` |
| 8581 | `x*y - y1 + y2` | ordinary | — | 2 | ODE | `x**3` |
| 8587 | `3*x*y1 + 2*y + y2` | ordinary | (1, 1) | 2 | value | `1` |
| 8588 | `-2*x*y1 + (1 - x**2)*y2 + 30*y` | ordinary | (0, 15/8) | 2 | value | `2` |
| 8590 | `(x - 2)**2*y2 + (x + 2)*y1 - y` | ordinary | — | 1 | ODE | `-x**3/6` |
| 8595 | `(x - 1)*y + y2` | ordinary | — | 2 | ODE | `7*x**3/6` |
| 8605 | `(4*x**2 - 12*x + 8)*y2 + y - 2*y1` | ordinary | — | 2 | ODE | `197*x**3/96` |
| 8606 | `(2*x - 3)*y1 + (2*x**2 - 10*x + 12)*y2 - 8*y` | ordinary | — | 2 | ODE | `-22649*x**3/1152` |
| 8610 | `(-1/9 + exp(-2*x))*y + y2` | ordinary | — | 2 | ODE | `8*x` |
| 8623 | `4*y + y2` | ordinary | — | 2 | ODE | `-8*x**3/3` |
| 8772 | `x*(1 - x)*y1 + y*exp(x) + y2` | default | — | 2 | ODE | `-4*x` |
| 8979 | `(x**2 + 1)*y2 + y` | ordinary | (0, 1) | 2 | value | `2` |
| 8980 | `y*exp(x) + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 9297 | `-x*y1/(x - 1) + y2 + y/(x - 1)` | default | — | 2 | ODE | `-x**3/3` |

Row 8153 is a scaled equation, `x**2*(y''+y'+y)=0`. Both engines
return the same ordinary jet with `O(x**6)`. For `C1=1, C2=2`, its
residual in the original scaled equation is `x**5/2 + O(x**6)`.
The leading coefficient vanishes quadratically, so the cutoff is six,
not four. Equivalently, on punctured neighborhoods the normalized
residual is `x**3/2 + O(x**4)`.

### Mixed sixth- and eighth-order witnesses

`n` is the displayed Taylor order; for `ordinary` pass the explicit
ordinary hint with `n` and `x0=0`. For `default` leave the hint and
order unspecified. The residual cutoff is `n-2` in this table. The
returned expressions match pinned SymPy 1.14.0 byte-for-byte.

| Rows | Input residual | n | Hint | Initial data | C2 | Check | Witness |
| --- | --- | ---: | --- | --- | ---: | --- | --- |
| 9381, 9388, 9536 | `x*y1 + y + y2` | 8 | ordinary | — | 2 | ODE | `2*x**5/5` |
| 9382 | `x*y - y1 + y2` | 8 | ordinary | — | 2 | ODE | `-13*x**5/120` |
| 9385 | `x*y1 + (x**2 + 1)*y2 + y` | 8 | ordinary | — | 2 | ODE | `13*x**5/3` |
| 9386 | `(x + 1)*y1 - y + y2` | 8 | ordinary | — | 2 | ODE | `x**5/20` |
| 9389 | `-x*y + y1 + y2` | 8 | ordinary | (1, 0) | 2 | value | `1` |
| 9390 | `-x*y + y1 + y2` | 8 | ordinary | (0, 1) | 2 | value | `2` |
| 9399, 9528 | `y*sin(x) + y2` | 8 | ordinary | — | 2 | ODE | `-4*x` |
| 9433 | `x*y1 + y + 2*y2` | 8 | ordinary | — | 2 | ODE | `x**5/10` |
| 9434 | `(x**2 + 4)*y2 + y - y1` | 8 | ordinary | — | 2 | ODE | `2513*x**5/24576` |
| 9436 | `-x*y - (x + 1)*y1 + y2` | 8 | ordinary | — | 2 | ODE | `-113*x**5/60` |
| 9437 | `(x - 1)*y2 + (x + 1)*y1 + y` | 8 | ordinary | — | 2 | ODE | `1149*x**5/20` |
| 9504, 9843 | `y + y2` | 8 | ordinary | — | 2 | ODE | `x**5/120` |
| 9506 | `-y + y2` | 8 | ordinary | — | 2 | ODE | `-x**5/120` |
| 9508 | `-y1 + y2` | 8 | ordinary | — | 2 | ODE | `-1` |
| 9510 | `2*y1 + y2` | 8 | ordinary | — | 2 | ODE | `2` |
| 9514 | `-2*x*y1 + y + y2` | 8 | ordinary | — | 2 | ODE | `-3*x**5/8` |
| 9515 | `-x*y1 + 2*y + y2` | 8 | ordinary | — | 2 | ODE | `x**5/40` |
| 9517, 9860 | `2*x*y1 + 2*y + y2` | 8 | ordinary | — | 2 | ODE | `16*x**5/5` |
| 9519 | `x*y1 + (x + 2)*y2 - y` | 8 | ordinary | — | 2 | ODE | `-x**5/40` |
| 9520 | `(-x - 1)*y1 - y + y2` | 8 | ordinary | — | 2 | ODE | `-77*x**5/30` |
| 9522 | `3*x*y1 + (x**2 + 2)*y2 - y` | 8 | ordinary | — | 2 | ODE | `119*x**5/60` |
| 9524 | `-x*y1 + (x - 1)*y2 + y` | 8 | ordinary | (-2, 6) | 2 | value | `4` |
| 9525 | `(x - 2)*y1 + (x + 1)*y2 + y` | 8 | ordinary | (2, -1) | 1 | value | `-1` |
| 9526 | `-2*x*y1 + 8*y + y2` | 8 | ordinary | (3, 0) | 2 | value | `-1` |
| 9527 | `2*x*y1 + (x**2 + 1)*y2` | 8 | ordinary | (0, 1) | 2 | value | `1` |
| 9529 | `-y + exp(x)*y1 + y2` | 8 | ordinary | — | 2 | ODE | `-2*x` |
| 9530 | `5*y + cos(x)*y2 + y1` | 8 | ordinary | — | 2 | ODE | `-55*x**2/2` |
| 9537 | `y*cos(x) + y2` | 8 | ordinary | (1, 1) | 2 | value | `1` |
| 9544 | `(x - 2)*y + (x + 3)*y1 + (x**2 + x - 6)*y2` | 8 | ordinary | — | 2 | ODE | `2891*x**5/19440` |
| 9598 | `-x*y1 - y + y2` | 8 | ordinary | — | 2 | ODE | `-2*x**5/5` |
| 9599 | `(x - 1)*y2 + 3*y` | 8 | ordinary | — | 2 | ODE | `243*x**5/8` |
| 9602 | `y + cos(x)*y2` | 8 | ordinary | — | 2 | ODE | `-5*x**2` |
| 9603 | `x*y1 + 2*y + y2` | 8 | ordinary | (3, -2) | 2 | value | `-1` |
| 9604 | `(x + 2)*y2 + 3*y` | 8 | ordinary | (0, 1) | 2 | value | `2` |
| 9605 | `x*y + (1 - 2*sin(x))*y2` | 8 | ordinary | — | 2 | ODE | `-4*x**2` |
| 9844 | `-9*y + y2` | 8 | ordinary | — | 2 | ODE | `-243*x**5/40` |
| 9845 | `3*x*y1 + 3*y + y2` | 8 | ordinary | — | 2 | ODE | `54*x**5/5` |
| 9846 | `(4*x**2 + 1)*y2 - 8*y` | 8 | ordinary | — | 2 | ODE | `-384*x**5/5` |
| 9847 | `(1 - 4*x**2)*y2 + 8*y` | 8 | ordinary | — | 2 | ODE | `384*x**5/5` |
| 9849 | `10*x*y1 + (x**2 + 1)*y2 + 20*y` | 8 | ordinary | — | 2 | ODE | `1260*x**5` |
| 9852 | `2*x*y1 + 5*y + y2` | 8 | ordinary | — | 2 | ODE | `77*x**5/8` |
| 9853 | `6*x*y1 + (x**2 + 4)*y2 + 4*y` | 8 | ordinary | — | 2 | ODE | `63*x**5/8` |
| 9856 | `6*x*y1 + (1 - 4*x**2)*y2 - 4*y` | 8 | ordinary | — | 2 | ODE | `9*x**5` |
| 9861 | `3*x*y1 + 7*y + y2` | 8 | ordinary | — | 2 | ODE | `88*x**5/3` |
| 9862 | `9*x*y1 - 36*y + 2*y2` | 8 | ordinary | — | 2 | ODE | `729*x**5/160` |
| 9864 | `3*x*y1 + (x**2 + 4)*y2 - 8*y` | 8 | ordinary | — | 2 | ODE | `-63*x**5/128` |
| 9865 | `(9*x**2 + 1)*y2 - 18*y` | 8 | ordinary | — | 2 | ODE | `-4374*x**5/5` |
| 9866 | `13*x*y1 + (3*x**2 + 1)*y2 + 7*y` | 8 | ordinary | — | 2 | ODE | `1408*x**5` |
| 9867 | `11*x*y1 + (2*x**2 + 1)*y2 + 9*y` | 8 | ordinary | — | 2 | ODE | `936*x**5` |
| 9962 | `-10*x*y1 + (1 - x**2)*y2 - 18*y` | 8 | ordinary | — | 2 | ODE | `-5544*x**5/5` |
| 9964 | `2*x*y1 - 8*y + y2` | 8 | ordinary | — | 2 | ODE | `x**5/5` |
| 9972 | `(x**2 + 1)*y2 - 2*y` | 8 | ordinary | — | 2 | ODE | `-6*x**5/5` |
| 10191 | `-3*x*y + (x + 1)*(3*x - 1)*y2 + cos(x)*y1` | 6 | ordinary | — | 2 | ODE | `5*x**2/2` |
| 10196 | `(x - 6)*y + y2` | 6 | ordinary | — | 2 | ODE | `2*x**3` |
| 10222 | `-x*y + 2*x*y1 + cos(x)*y2` | 6 | ordinary | — | 1 | ODE | `-7*x**3/6` |
| 10244 | `(x - 1)*y + y2` | 6 | ordinary | — | 2 | ODE | `7*x**3/6` |

### Remaining matched sixth-order witnesses from the next cohort slice

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 10445 | `y*cos(x)**2 + tan(x)*y1 + y2` | default | — | 2 | ODE | `-2*x` |
| 10477 | `x*y1 - 4*y + 3*y2` | default | — | 2 | ODE | `-x**3/6` |
| 10478 | `-2*x*y1 + 10*y + 5*y2` | default | — | 2 | ODE | `-16*x**3/15` |
| 10481 | `x*y1 - 2*y + y2` | default | — | 2 | ODE | `x**3/6` |
| 10487, 10490, 10493, 10496 | `x*y1 + (1 - x)*y2 - y` | default | — | 2 | ODE | `-x**3/3` |
| 10491, 10495, 10497, 10529 | `x*y1 + 2*y + y2` | default | — | 2 | ODE | `-5*x**3/2` |
| 10494 | `x*y1 + 3*y + 2*y2` | default | — | 2 | ODE | `-2*x**3` |
| 10500, 10514 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 10505 | `(2*x + 1)*y2 - (2*x + 3)*y - 2*y1` | default | — | 2 | ODE | `-13*x**3/6` |
| 10516 | `(3*x - 1)*y2 - (3*x + 2)*y1 - (6*x - 8)*y` | default | — | 2 | ODE | `49*x**3/6` |
| 10517 | `x*y1 + (x + 2)*y2 + 3*y` | default | — | 2 | ODE | `7*x**3/2` |
| 10531 | `(32 - 16*x)*y1 + (2*x**2 - 8*x + 11)*y2 + 36*y` | default | — | 2 | ODE | `-36352*x**3/1331` |
| 10532 | `(x - 3)*y1 + 3*y + y2` | default | — | 2 | ODE | `-x**3` |
| 10533 | `(32 - 8*x)*y1 + (x**2 - 8*x + 14)*y2 + 20*y` | default | — | 2 | ODE | `-2242*x**3/343` |
| 10540 | `x*y1 + (3*x + 1)*y2 + 2*y` | default | — | 2 | ODE | `-99*x**3/2` |
| 10541 | `(15*x + 2)*y1 + (3*x**2 + x + 1)*y2 + 12*y` | default | — | 2 | ODE | `3015*x**3/2` |
| 10542 | `(x + 1)*y1 + (x + 2)*y2 + 3*y` | default | — | 2 | ODE | `35*x**3/6` |
| 10543 | `(x + 2)*y1 + (x + 4)*y2 + 2*y` | default | — | 2 | ODE | `5*x**3/4` |
| 10546 | `(7*x + 1)*y1 + (2*x**2 + x + 1)*y2 + 2*y` | default | — | 2 | ODE | `141*x**3/2` |
| 10549 | `(4*x + 2)*y2 - (4*x + 6)*y - 4*y1` | default | — | 2 | ODE | `-13*x**3/3` |

### Other matched occurrences of ordinary jets

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 10672, 11092 | `(-4*x - 4)*y + (x**2 + 2*x + 1)*y1 + y2` | default | — | 2 | ODE | `-11*x**3/2` |
| 10688, 11108 | `(2*x - 2)*y1 + 4*y + y2` | default | — | 2 | ODE | `-34*x**3` |
| 10691, 11116 | `2*x*y1 + 4*y + y2` | default | — | 2 | ODE | `-10*x**3` |
| 10692, 11117 | `x*y1 + 3*y + y2` | default | — | 2 | ODE | `-4*x**3` |
| 10696, 11121 | `x*y1 + (x + 2)*y + y2` | default | — | 2 | ODE | `-37*x**3/6` |
| 10698, 11123 | `x*y1 + 4*y + 4*y2` | default | — | 2 | ODE | `-35*x**3/24` |
| 10699, 11124 | `x*y1 - 4*y + y2` | default | — | 2 | ODE | `-x**3/2` |
| 10762, 11192 | `-x*y1 + (2*x - 3)*y2 + y` | default | — | 2 | ODE | `2*x**3/9` |
| 10763, 11193 | `-x*y1 - 3*y + y2` | default | — | 2 | ODE | `-4*x**3` |
| 10765, 10785, 11195, 11214 | `-x*y1 + 2*y + y2` | default | — | 2 | ODE | `x**3/6` |
| 10777 | `-2*x*y1 + 8*y + y2` | default | — | 2 | ODE | `-2*x**3` |
| 10781, 10789, 10883, 10901, 10935, 11210, 11218 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 10783, 10784, 11212, 11213 | `x*y1 + (x**2 - 2*x + 10)*y2 - 4*y` | default | — | 2 | ODE | `299*x**3/1500` |
| 10786, 11215 | `x*y1 + (x + 2)*y2 - y` | default | — | 2 | ODE | `-x**3/6` |
| 10806, 10892, 10896, 10898, 10950, 11235 | `x*y1 + 2*y + y2` | default | — | 2 | ODE | `-5*x**3/2` |
| 10867 | `(x + 1)*y2 - (x + 2)*y1 + y` | default | — | 1 | ODE | `-x**3/6` |
| 10874 | `x*y1 - 4*y + 3*y2` | default | — | 2 | ODE | `-x**3/6` |
| 10875 | `-2*x*y1 + 10*y + 5*y2` | default | — | 2 | ODE | `-16*x**3/15` |
| 10878 | `x*y1 - 2*y + y2` | default | — | 2 | ODE | `x**3/6` |
| 10888, 10891, 10894, 10897 | `x*y1 + (1 - x)*y2 - y` | default | — | 2 | ODE | `-x**3/3` |
| 10895 | `x*y1 + 3*y + 2*y2` | default | — | 2 | ODE | `-2*x**3` |
| 10904, 10926 | `(2*x + 1)*y2 - (2*x + 3)*y - 2*y1` | default | — | 2 | ODE | `-13*x**3/6` |
| 10909 | `(1 - 2*x)*y2 + (2*x - 3)*y + 2*y1` | default | — | 2 | ODE | `x**3/2` |
| 10922, 10937 | `(3*x - 1)*y2 - (3*x + 2)*y1 - (6*x - 8)*y` | default | — | 2 | ODE | `49*x**3/6` |
| 10938 | `x*y1 + (x + 2)*y2 + 3*y` | default | — | 2 | ODE | `7*x**3/2` |
| 10951 | `(32 - 16*x)*y1 + (2*x**2 - 8*x + 11)*y2 + 36*y` | default | — | 2 | ODE | `-36352*x**3/1331` |
| 10952 | `(x - 3)*y1 + 3*y + y2` | default | — | 2 | ODE | `-x**3` |
| 10953 | `(32 - 8*x)*y1 + (x**2 - 8*x + 14)*y2 + 20*y` | default | — | 2 | ODE | `-2242*x**3/343` |
| 10960 | `x*y1 + (3*x + 1)*y2 + 2*y` | default | — | 2 | ODE | `-99*x**3/2` |
| 10961 | `(15*x + 2)*y1 + (3*x**2 + x + 1)*y2 + 12*y` | default | — | 2 | ODE | `3015*x**3/2` |
| 10962 | `(x + 1)*y1 + (x + 2)*y2 + 3*y` | default | — | 2 | ODE | `35*x**3/6` |
| 10963 | `(x + 2)*y1 + (x + 4)*y2 + 2*y` | default | — | 2 | ODE | `5*x**3/4` |
| 10966 | `(7*x + 1)*y1 + (2*x**2 + x + 1)*y2 + 2*y` | default | — | 2 | ODE | `141*x**3/2` |
| 10969 | `(4*x + 2)*y2 - (4*x + 6)*y - 4*y1` | default | — | 2 | ODE | `-13*x**3/3` |

Rows 14193 and 14197 repeat the exact sixth-order witnesses of 10445
and 12410 respectively, with the same pinned and compatibility answers.

### Further matched ordinary-jet witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 14390 | `x*y1 + y + y2` | default | — | 2 | ODE | `-4*x**3/3` |
| 14467 | `4*x*y1 + (x**2 + 1)*y2 + 2*y` | default | — | 2 | ODE | `-20*x**3` |
| 14620 | `(x + 1)*y - (x**2 + x)*y1 + (x**2 - x + 1)*y2` | default | — | 2 | ODE | `4*x**3/3` |
| 14778 | `x*y1 + y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 14779 | `8*x*y1 - 4*y + y2` | ordinary | — | 2 | ODE | `-40*x**3/3` |
| 14782 | `x*y1 + (3*x + 2)*y + y2` | ordinary | — | 2 | ODE | `-27*x**3/2` |
| 14783 | `-x*y1 + (3*x - 2)*y + y2` | ordinary | — | 2 | ODE | `17*x**3/2` |
| 14785 | `2*x*y + (x - 1)*y2 - (3*x - 2)*y1` | ordinary | — | 2 | ODE | `49*x**3/6` |
| 14787 | `(x + 2)*y1 + (x + 3)*y2 + y` | ordinary | — | 2 | ODE | `22*x**3/27` |
| 14788 | `-x*y1 - y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 14789 | `x*y1 - 2*y + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 14791 | `-2*x*y1 + (2*x**2 - 3)*y2 + y` | ordinary | (-1, 5) | 2 | value | `3` |
| 14879 | `y - tan(x)*y1 + y2` | default | — | 2 | ODE | `2*x` |

Row 14621 repeats the differing recurrence outputs in 2398 and 2578.

Further matches at `n=6, x0=0` (no data), with
`C1=1, C2=2` as above:

| Rows | Input residual | First nonzero term below degree four |
| --- | --- | --- |
| 14989, 15185, 15325 | `(x-1)*y2-x*y1+y` | `x**3/3` |
| 15013 | `(x**2+1)*y2+y` | `-7*x**3/6` |
| 15015 | `y2-2*x*y1-4*y` | `-10*x**3` |
| 15016 | `y2-2*x*y1+4*y` | `2*x**3/3` |
| 15188 | `y2+2*x*y1+2*y` | `-16*x**3/3` |
Rows 15013, 15015 and 15016 use the explicit ordinary-series hint; the
remaining rows in the table use default dispatch.

For row 15181, solve `(x**2+1)*y2+(x-1)*y1+y=0` with
`y(0)=0, y'(0)=1`. Pinned default applies the data and gives
`x+x**2/2-x**3/6-x**4/4+O(x**6)`, with residual `-2*x**3/3` below degree
four. The measured Bela answer was a general jet and dropped the data;
the separate default-IVP patch matches pinned output and both conditions.

Rows 16453 and 16454 have the same default-hint sixth-order result for
`y2+x**2*y1-4*y=0`, with leading residual `16*x**3/3` under the usual
specialization `C1=1, C2=2`. Row 16468 has the same residual witness
as the sign-reflected counterpart of 14989: for
`(x+1)*y2+x*y1-y=0`, the first nonzero term is `x**3/3`.

### More explicit-hint jets by order

| Rows | Input residual | n | Hint | Initial data | C2 | Check | Witness |
| --- | --- | ---: | --- | --- | ---: | --- | --- |
| 16849 | `(x**2 + 1)*y2 - 2*y` | 6 | ordinary | — | 2 | ODE | `4*x**3/3` |
| 16850 | `x*y1 + y + y2` | 6 | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 16851 | `2*x*y1 + (x**2 + 4)*y2` | 6 | ordinary | — | 2 | ODE | `-2*x**3` |
| 16853 | `-5*x*y1 + (4 - x**2)*y2 - 3*y` | 6 | ordinary | — | 2 | ODE | `-8*x**3` |
| 16854 | `-x*y1 + (1 - x**2)*y2 + 4*y` | 6 | ordinary | — | 2 | ODE | `5*x**3/2` |
| 16859 | `-x*y - 2*y1 + y2` | 6 | ordinary | — | 2 | ODE | `-17*x**3/3` |
| 16863 | `4*y + y2` | 5 | ordinary | — | 2 | ODE | `-16*x**2` |
| 16865 | `y*exp(2*x) + y2` | 4 | ordinary | — | 2 | ODE | `-7*x` |
| 16868 | `-x*y - sin(x)*y1 + y2` | 5 | ordinary | — | 2 | ODE | `2*x` |
| 16876 | `exp(3*x)*y2 + sin(x)*y1 + 2*y/(x**2 + 4)` | 6 | ordinary | — | 2 | ODE | `4*x` |
| 16886 | `3*x*y1 - y*exp(x) + y2` | 6 | ordinary | — | 2 | ODE | `4*x` |
| 16890 | `(12*x + 2)*y + (6*x**2 + 2*x + 1)*y1 + y2` | 6 | ordinary | — | 2 | ODE | `-527*x**3/6` |
| 16895 | `-y*exp(x) + y2` | 8 | ordinary | — | 2 | ODE | `4*x` |
| 16896 | `y*cos(x) + y2` | 10 | ordinary | — | 2 | ODE | `5*x**2` |
| 16897 | `y*cos(x) + sin(x)*y1 + y2` | 7 | ordinary | — | 2 | ODE | `-2*x` |
| 16903 | `3*(x - 2)**2*y2 - (4*x - 20)*y1 + 2*y` | 6 | ordinary | — | 2 | ODE | `2*x**3/3` |

### Additional sixth-order explicit-hint witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 17700 | `-18*y + 3*y1 + y2` | ordinary | — | 2 | ODE | `1323*x**3/2` |
| 17701 | `30*y - 11*y1 + y2` | ordinary | — | 2 | ODE | `35609*x**3/6` |
| 17702 | `y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 17704 | `(-2*x - 2)*y2 + 4*y + 2*y1` | ordinary | — | 2 | ODE | `-4*x**3` |
| 17705 | `3*x*y1 + (3*x + 2)*y2` | ordinary | — | 2 | ODE | `9*x**3` |
| 17706 | `(3*x + 1)*y2 - 2*y - 3*y1` | ordinary | — | 2 | ODE | `22*x**3/3` |
| 17707 | `(2 - x**2)*y2 + (2*x - 2)*y1 + 4*y` | ordinary | — | 2 | ODE | `-5*x**3` |
| 17708 | `-x*y1 + 4*y + y2` | ordinary | — | 2 | ODE | `-x**3/2` |
| 17709 | `2*x*y1 + (2*x**2 + 2)*y2 - 3*y` | ordinary | — | 2 | ODE | `5*x**3/4` |
| 17710 | `(3 - 2*x)*y2 - 2*y + 2*y1` | ordinary | (3, -2) | 2 | value | `-1` |
| 17712 | `2*x*y1 + (2*x**2 - 1)*y2 - 3*y` | ordinary | (-2, 2) | 2 | value | `4` |
| 17804 | `4*y - 4*y1 + y2` | ordinary | — | 2 | ODE | `88*x**3/3` |
| 17806 | `2*x*y1 + (2*x**2 - 1)*y2 - 3*y` | ordinary | — | 2 | ODE | `-5*x**3/2` |

### Further sixth-order and IVP witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 18312 | `(2*x + 1)**2*y2 - (4*x + 2)*y1 + 4*y` | default | — | 2 | ODE | `-48*x**3` |
| 18325 | `(2*x + 1)*y2 + (4*x - 2)*y1 - 8*y` | default | — | 2 | ODE | `-8*x**3/3` |
| 18330 | `y*cos(x)**2 + tan(x)*y1 + y2` | default | — | 2 | ODE | `-2*x` |
| 18392 | `-sin(x)*y1 + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 18397 | `x*y1 + y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 18401 | `-y*exp(x) + y2` | ordinary | — | 2 | ODE | `4*x` |

Row 18768 repeats the `x**3/3` residual of 14989 with identical
pinned and measured Bela answers.

### Other repeated and translated ordinary-series cases

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 19197 | `(2*x + 1)*y2 + (4*x - 2)*y1 - 8*y` | default | — | 2 | ODE | `-8*x**3/3` |
| 19447 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 19467 | `-x*y1/(x - 1) + y2 + y/(x - 1)` | default | — | 2 | ODE | `-x**3/3` |
| 19603 | `x*y1 + y + y2` | default | — | 2 | ODE | `-4*x**3/3` |
| 19604 | `x*y1 + y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 19605 | `-x*y + y1 + y2` | ordinary | — | 2 | ODE | `x**3/3` |
| 19613 | `y*sin(x) + y2` | ordinary | — | 2 | ODE | `-4*x` |

### Further translated and variable-coefficient ordinary jets

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 20119 | `(2*x + 5)**2*y2 + (12*x - 30)*y1 + 8*y` | default | — | 2 | ODE | `-1232*x**3/125` |
| 20120 | `(2*x - 1)**3*y2 + (2*x - 1)*y1 - 2*y` | default | — | 2 | ODE | `-1345*x**3/6` |
| 20166 | `y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 20167 | `x*y1 + (2*x**2 + 1)*y2 + 2*y` | ordinary | — | 2 | ODE | `-17*x**3/2` |
| 20193 | `(3 - x)*y2 + (6 - 3*x)*y - (9 - 4*x)*y1` | default | — | 2 | ODE | `151*x**3/18` |
| 20199 | `5*y - 2*tan(x)*y1 + y2` | default | — | 2 | ODE | `4*x` |
| 20209 | `(x - 3)*y2 + (3*x - 6)*y - (4*x - 9)*y1` | default | — | 2 | ODE | `-151*x**3/18` |
| 20214 | `-x*cos(x)*y1 + (x*sin(x) + cos(x))*y2 + y*cos(x)` | default | — | 2 | ODE | `2*x**2` |

### More matched variable-coefficient jets and conditions

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 20533 | `(2*x + 5)**2*y2 - (12*x + 30)*y1 + 8*y` | default | — | 2 | ODE | `-16*x**3/125` |
| 20626 | `(3 - x)*y2 + (6 - 3*x)*y - (9 - 4*x)*y1` | default | — | 2 | ODE | `151*x**3/18` |
| 20647 | `y*cos(x)**2 + tan(x)*y1 + y2` | default | — | 2 | ODE | `-2*x` |
| 20806 | `-x*cos(x)*y1 + (x*sin(x) + cos(x))*y2 + y*cos(x)` | default | — | 2 | ODE | `2*x**2` |
| 20811 | `y - 2*tan(x)*y1 + y2` | default | — | 2 | ODE | `4*x` |
| 20863 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 20907 | `9*y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 20912 | `-x*y1 - y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |

For row 20917 use `y2/x+(3*x-12)*y1/(x+6)+x**2*(x-2)*y/(x-1)=0`
with the explicit ordinary hint, `x0=0, n=6`. With `C1=1, C2=2`, the
pinned and measured jets give the same leading residual `-4/(3*x)`.
The pole in the leading coefficient reduces the residual cutoff to
three; the refuting Laurent term is below it.

### Further sixth-order ordinary jets

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 21175 | `y2 + (x**5 + 1)*y/(x**4 + 5)` | default | — | 2 | ODE | `x/5` |
| 21176 | `sqrt(x**6 + 3*x**5 + 1)*y + y2` | default | — | 2 | ODE | `-x**3/6` |
| 21181 | `-x*y1/4 + y + y2` | default | — | 2 | ODE | `-x**3/32` |
| 21289 | `x*y1 + y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 21479 | `(x - 1)*y - (x + 1)*y1 + y2` | default | — | 2 | ODE | `-13*x**3/6` |

### Additional ordinary jets and initial data

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 21647, 21667 | `-x*y1 + 2*y + y2` | ordinary | — | 2 | ODE | `x**3/6` |
| 21662 | `y + y2` | ordinary | (0, 1) | 2 | value | `2` |
| 21665 | `y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 21666 | `4*y + y2` | ordinary | — | 2 | ODE | `-8*x**3/3` |
| 21668 | `-x*y1 - y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 21669 | `-6*x*y1 + (1 - x**2)*y2 - 4*y` | ordinary | — | 2 | ODE | `-140*x**3/3` |
| 21705 | `-y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 21750 | `y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 21921 | `3*x*y1 + (2*x**2 + 1)*y2 - 6*y` | ordinary | — | 2 | ODE | `15*x**3/2` |
| 21961 | `x*y1 - 2*y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 21962 | `-8*x*y1 + (x**2 + 1)*y2 + 20*y` | ordinary | — | 2 | ODE | `-4*x**3` |
| 22101 | `x*y1 + 2*y + y2` | default | — | 2 | ODE | `-5*x**3/2` |

For the following repeats and variants, use the explicit ordinary hint,
`n=6, x0=0`, no initial data, and `C1=1, C2=2`:

| Row | Input residual | First nonzero residual term below degree four |
| --- | --- | --- |
| 22199 | `exp(x)*y2+sin(x)*y1+x*y` | `-2*x` |
| 22202 | `y2-x*y1+2*y` | `x**3/6` |
| 22203 | `y2+y` | `-x**3/6` |

### Additional ordinary sixth-order witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 22790 | `y*cos(x)**2 + tan(x)*y1 + y2` | default | — | 2 | ODE | `-2*x` |
| 22817 | `(sin(x) + 1)*y + cos(x)*y1 + y2` | default | — | 2 | ODE | `-4*x` |
| 22843 | `-y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 22846 | `x*y1 + y + y2` | ordinary | — | 2 | ODE | `-4*x**3/3` |
| 22848 | `(1 - x**2)*y2 + y` | ordinary | (1, 0) | 2 | value | `1` |
| 22852 | `-2*x*y1 + (1 - x**2)*y2 + 6*y` | ordinary | — | 2 | ODE | `4*x**3` |
| 22861 | `x*y1 - 2*y + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 22862 | `-2*x*y1 + 4*y + y2` | ordinary | — | 2 | ODE | `2*x**3/3` |
| 22866 | `y*exp(x) + y2` | ordinary | (1, 0) | 2 | value | `1` |
| 22867 | `y*sin(x) + cos(x)*y2` | ordinary | — | 2 | ODE | `-4*x` |
| 22868, 22893 | `y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 22884 | `(1 - x)*y2 + (2 - 4*x)*y1 - y` | ordinary | — | 2 | ODE | `-65*x**3/6` |
| 22899 | `(1 - x**2)*y2 + 2*y - 2*y1` | ordinary | (3, 4) | 2 | value | `-1` |
| 23297 | `y*exp(x) + cos(x)*y1 + y2` | default | — | 2 | ODE | `-4*x` |
| 23317 | `-x*y + 4*tan(x)*y1 + y2` | default | — | 2 | ODE | `-8*x` |

Row 23308 is the IVP `(1-x)*y2-x*y1+exp(x)*y=0`, `y(0)=0`,
`y'(0)=4`. The pinned default returns a sixth-order jet satisfying
those data, but its residual still starts at `-4*x**2`. The measured
Bela jet did not apply the data and its residual starts at `-4*x`
for `C1=1,C2=2`. The separate patch restores the default initial-data
behavior without changing the pinned recurrence.

### Additional pinned ordinary-hint cases

| Rows | Input residual | n | Hint | Initial data | C2 | Check | Witness |
| --- | --- | ---: | --- | --- | ---: | --- | --- |
| 23452, 23453 | `x*y1 + y + y2` | 6 | ordinary | (1, 0) | 2 | value | `1` |
| 23454, 23455 | `y*exp(x) + y1 + y2` | 6 | ordinary | (2, 1) | 2 | ODE | `-4*x` |
| 23456 | `(x + 3)*y + y2` | 6 | ordinary | (1, 0) | 2 | value | `1` |
| 23458, 23459, 23460 | `-2*x*y1 + y + y2` | 6 | ordinary | (2, 1) | 2 | ODE | `-5*x**3/6` |
| 23461 | `y*cos(x) + y2` | 6 | ordinary | (0, 1) | 2 | value | `2` |
| 23462 | `y + y2` | 6 | ordinary | — | 2 | ODE | `-x**3/6` |
| 23468 | `-x*y + (2*x**2 + 1)*y2 + 3*y1` | 6 | ordinary | — | 2 | ODE | `14*x**3` |
| 23686 | `(-2*x - 1)*y1 + y + y2` | 6 | ordinary | — | 2 | ODE | `x**3/2` |
| 23687 | `(1 - 2*x)*y1 + 2*y + y2` | 6 | ordinary | — | 2 | ODE | `-35*x**3/6` |
| 23688 | `x*y + (1 - x)*y2 - y1` | 6 | ordinary | — | 2 | ODE | `11*x**3/6` |
| 23690 | `(x - 1)**2*y2 - (x**2 - x)*y1 + y` | 6 | ordinary | — | 2 | ODE | `4*x**3` |
| 23703 | `x*y + (1 - x)*y1 + (x + 1)*y2` | 6 | ordinary | — | 2 | ODE | `-17*x**3/3` |
| 23707 | `-2*x*y1 + 4*y + y2` | 6 | ordinary | (1, 0) | 2 | value | `1` |
| 23708 | `-2*x*y1 + (1 - x**2)*y2 + 6*y` | 6 | ordinary | (1, 0) | 2 | value | `1` |
| 23712 | `-x*y1 + (1 - x**2)*y2 + 4*y` | 6 | ordinary | (1, 0) | 2 | value | `1` |
| 23721 | `-x*y1 + (x - 1)*y2 + y` | 6 | ordinary | (0, 1) | 2 | value | `2` |
| 23722 | `-2*x*y1 + 4*y + y2` | 6 | ordinary | (0, 1) | 2 | value | `2` |
| 23723 | `-2*x*y1 + (1 - x**2)*y2 + 6*y` | 6 | ordinary | (0, 1) | 2 | value | `2` |
| 23726 | `(x + 1)*y1 - y + y2` | 6 | ordinary | (1, -1) | 2 | value | `1` |
| 23727 | `(-x - 1)*y1 - y + y2` | 6 | ordinary | — | 2 | ODE | `-17*x**3/3` |
| 23730 | `-2*x*y1 + (1 - x**2)*y2 + 6*y` | 6 | ordinary | — | 2 | ODE | `4*x**3` |
| 23733 | `-x*y1 + (1 - x**2)*y2 + 4*y` | 6 | ordinary | — | 2 | ODE | `5*x**3/2` |
| 23736 | `-2*x*y1 + 4*y + y2` | 6 | ordinary | — | 2 | ODE | `2*x**3/3` |
| 23770 | `(x - 1)*(x + 2)*y2 + (x + 1/2)*y1 - 2*y` | 6 | ordinary | — | 2 | ODE | `-1141*x**3/256` |
| 23771 | `(x**2 - 1/4)*y2 - 6*y + 2*y1` | 6 | ordinary | — | 2 | ODE | `-704*x**3` |

### Final sixth-order witnesses

| Rows | Input residual | Hint | Initial data | C2 | Check | Witness |
| --- | --- | --- | --- | ---: | --- | --- |
| 24059 | `x*y1 + (3*x - 9)*y + y2` | default | — | 2 | ODE | `25*x**3` |
| 24098 | `-2*x*y1 + y + y2` | ordinary | — | 2 | ODE | `-5*x**3/6` |
| 24100 | `-2*x*y1 + (1 - x**2)*y2 + 20*y` | ordinary | — | 2 | ODE | `-24*x**3` |
| 24101 | `-2*x*y1 + (1 - x**2)*y2 + 56*y` | ordinary | — | 2 | ODE | `-396*x**3` |
| 24102 | `-8*x*y1 + (4 - 4*x**2)*y2 + 3*y` | ordinary | — | 2 | ODE | `-75*x**3/8` |
| 24103 | `3*x*y1 + (x**2 + 2)*y2 - y` | ordinary | — | 2 | ODE | `-7*x**3/3` |
| 25208 | `y*sin(x) + 2*y1 + y2` | default | — | 2 | ODE | `-4*x` |
| 25219, 25238 | `-x*y1 + (x - 1)*y2 + y` | default | — | 2 | ODE | `x**3/3` |
| 25277 | `-2*y*sec(x)**2 + y2` | default | — | 2 | ODE | `20*x**2` |
| 25279 | `-y*sec(x)**2 - tan(x)*y1 + y2` | default | — | 2 | ODE | `2*x` |
| 25281 | `(cos(2*x) + 1)*y2 - 4*y` | default | — | 2 | ODE | `40*x**2` |
| 25344 | `-y + y2` | ordinary | — | 2 | ODE | `-x**3/6` |
| 25345 | `y - 2*y1 + y2` | ordinary | — | 2 | ODE | `x**3/2` |
| 25347 | `2*y - 3*y1 + y2` | ordinary | — | 2 | ODE | `29*x**3/6` |
| 25348 | `(1 - x**2)*y2 + 2*y` | ordinary | — | 2 | ODE | `4*x**3/3` |
| 25350 | `-x*y1 + (x - 1)*y2 + y` | ordinary | — | 2 | ODE | `x**3/3` |
| 25353 | `-6*x*y1 + (1 - x**2)*y2 - 4*y` | ordinary | — | 2 | ODE | `-140*x**3/3` |

For row 25365 use `x*(y2-2*y1+y)=0` and request the explicit ordinary
hint with `n=6, x0=0`. The two pinned representations match. With
`C1=1, C2=2` the original residual has the exact term `x**4/2` below
its cutoff of degree five (the leading coefficient vanishes at zero).

## Default ordinary dispatch can discard the entire jet

For corpus occurrences **10534** and **10954**, pinned SymPy 1.14.0
returns `Eq(y(x), O(1))` from default `dsolve` with empty initial data:

```text
(2*x**2 + 4*x + 5)*y'' - (20*x + 20)*y' + 60*y = 0
```

The leading coefficient is 5 at zero, and the exact solution
`(x+1)**5 - 5*(x+1)**3 + 9*(x+1)/4` has value `-7/4` there.
Direct substitution gives zero. The returned `O(1)` specifies not one
Taylor coefficient, although default ordinary dispatch requests six.
This is a loss-of-precision witness, not a nonzero residual of a pinned
polynomial. Bela's old `O(x**6)` return is independently refuted at
degree three; its current two-constant jet has zero residual below
degree four. Both claims are covered by
`test_default_ordinary_jet_does_not_collapse_to_vacuous_order` in
`tests/py/solvers/ode/test_ordinary_jet_residual.py`. The duplicate inputs
share source SHA-256
`69d3e1906b08db466c2a2e6c08508065bce20fb7fa0d0ec3228a00bc52f2927a`.
