# Substitution captures bound variables and replaces a binder's own variable

Pinned SymPy 1.14.0 substitutes into an integral, sum, limit or any other
node with a bound variable as if the variable were an ordinary symbol. Three
cases illustrate how substitution can change binding:

- A replacement that mentions the bound variable's name is **captured**: it
  becomes the bound variable.
- The bound variable itself is **replaced** in limits and integral transforms.
- `ConditionSet` **leaves a free symbol** in its condition unless the
  replacement is a symbol or applied function.

With `x, y, z, s, t` symbols and `f` an undefined function:

| Call | SymPy 1.14 | Correct |
|---|---|---|
| `Integral(x*y, (x, 0, z)).subs(y, x)` | `Integral(x**2, (x, 0, z))`, which is `z**3/3` | `x*z**2/2` |
| `Integral(x*z, x).subs(x, z)` | `Integral(z**2, z)`, which is `z**3/3` | `Integral(x*z, (x, z))`, which is `z**3/2` |
| `Product(x + y, (x, 1, 2)).subs(y, x)` | `8` | `(x + 1)*(x + 2)` |
| `Limit(x*y, x, z).subs(y, x)` | `Limit(x**2, x, z)`, which is `z**2` | `x*z` |
| `Limit(x*y, x, z).subs(x, 2)` | `Limit(2*y, 2, z)` | unchanged: `x` is not free |
| `LaplaceTransform(f(t)*y, t, s).subs(t, 2)` | `LaplaceTransform(y*f(2), 2, s)` | unchanged |
| `LaplaceTransform(f(t)*y, t, s).subs(y, t)` | `LaplaceTransform(t*f(t), t, s)` | `t` times the transform of `f` |
| `Derivative(f(x)*y, x).subs({y: x}, simultaneous=True)` | `Derivative(x*f(x), x)` | `x*Derivative(f(x), x)`; SymPy's plain `subs` is right |
| `Subs(f(x, y), x, z).subs(y, x)` | `Subs(f(x, x), x, z)`, which is `f(z, z)` | `f(z, x)` |
| `ConditionSet(x, y < x, Reals).subs(y, x)` | `ConditionSet(x, x < x, Reals)`, an empty set | the reals above `x` |
| `ConditionSet(x, y < x, Reals).subs(y, 2)` | unchanged | `ConditionSet(x, 2 < x, Reals)` |
| `Lambda(x, x*y).subs(y, x)` | `Lambda(x, x**2)` | a function that multiplies by the free `x` |
| `Lambda(x, Integral(x*t, (t, 0, 1)))(t)` | `Integral(t**2, (t, 0, 1))`, which is `1/3` | `t/2` |
| `SeqFormula(x*y, (x, 0, 5)).subs(y, x)` | `SeqFormula(x**2, (x, 0, 5))` | the sequence `x*k` |

The correct values need no engine: the value of `Integral(x*y, (x, 0, z))`
is `y*z**2/2` whatever the integration variable is called, and at `y = x` that
is `x*z**2/2`. SymPy agrees when the integral is evaluated before the
substitution.

```python
from sympy import Integral, Limit, symbols

x, y, z = symbols('x y z')
e = Integral(x*y, (x, 0, z))
print(e.subs(y, x).doit())          # z**3/3
print(e.doit().subs(y, x))          # x*z**2/2
print(Limit(x*y, x, z).subs(x, 2))  # Limit(2*y, 2, z, dir='+')
```

SymPy's docstring of `_factor_sum_int` shows the effect as a warning:
`Sum(y, (x, 1, 3))` at `y = x` evaluates to `6`, and to `3*x` when the sum is
factored first. Both are `3*x` here. A substitution that SymPy refuses because
it would capture (`Sum(x*f(y), (x, 0, oo), (y, 0, oo)).subs(f(y), x + y)`,
"substitution cannot create dummy dependencies") is carried out.

sympy-Bela never replaces a bound variable, replaces free symbols in limits, points
and conditions, and renames the variable when a replacement would be captured:
`Integral(x*y, (x, 0, z)).subs(y, x)` is `Integral(_x*x, (_x, 0, z))`, with
`_x` a `Dummy` that has the name and assumptions of `x`. This holds for `subs`
and for the native `substitute`, sequential or simultaneous, and when a
`Lambda` is applied. One implementation (`crates/bela-core/src/build/subs/binder/`)
says what each node binds; `replace_matching` and `as_dummy` use it too.

What stays as in SymPy:

- `xreplace` is an exact structural replacement, bound variables included:
  `Integral(x, (x, 0, 1)).xreplace({x: y})` is `Integral(y, (y, 0, 1))`.
- An applied undefined function is replaced inside the scope of its argument:
  `Integral(f(x), (x, 0, 1)).subs(f(x), x**2)` says what `f` is, and there `x`
  is the integration variable.
- The points of a `Subs` with several variables are put in one after another,
  as `Subs.doit` does.

Regression tests: `tests/py/core/basic/test_subs_scopes.py`.

The replay seed is
`tests/py/fuzz/document_seeds/substitution-captures-bound-variables.json`.
