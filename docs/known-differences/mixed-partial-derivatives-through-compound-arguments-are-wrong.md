# Mixed partial derivatives through compound arguments

The simplest case is a mixed partial of an undefined function whose
arguments are not plain symbols:

```python
>>> import sympy as sp
>>> x, z = sp.symbols("x z", positive=True)
>>> h = sp.Function("h")
>>> d = sp.diff(h(sp.sqrt(z), sp.sqrt(x)), z, x)
>>> d
Subs(Derivative(h(_xi_1, _sqrt(x)), _xi_1, _sqrt(x)), _xi_1, sqrt(z))/(4*sqrt(x)*sqrt(z))
>>> sorted(map(str, d.free_symbols))
['_sqrt(x)', 'x', 'z']
```

The input has no symbol `_sqrt(x)`. It is one of the symbols `Subs` builds
internally to compare substitutions: `Subs.__new__` names them `_` plus
the point printed as a string. Differentiating the first `Subs` by `x`
substitutes into it (`Subs._eval_subs`, `Derivative._eval_subs`), and the
internal symbol escapes into the result as a variable of differentiation.
The correct result substitutes both arguments in one `Subs`:

```
Subs(Derivative(h(_xi_1, _xi_2), _xi_1, _xi_2), (_xi_1, _xi_2), (sqrt(z), sqrt(x)))/(4*sqrt(x)*sqrt(z))
```

The result is wrong, not just oddly written. With a concrete function in
place of `h`, it should reduce to a number at a point but doesn't:

```python
a, b = sp.symbols("a b")
hh = sp.Lambda((a, b), a**3 * b**5 + sp.sin(a * b))
pt = {z: sp.Rational(3, 2), x: sp.Rational(5, 3)}
want = sp.diff(hh(sp.sqrt(z), sp.sqrt(x)), z, x)
sp.N(want.subs(pt))  # 9.63049579462737
sp.N(d.subs(h, hh).doit().subs(pt))  # still depends on _sqrt(x)
```

Higher derivatives such as `diff(diff(h(sqrt(z), sqrt(x)), z, 2), x, 2)`
leak `_sqrt(z)` the same way. Derivatives by a single variable
(`diff(h(sqrt(z), sqrt(x)), z, 2)`) are correct. sympy-Bela gives the correct
form above.

The hunt-4 replay reproduced the escaped argument on both Bela interfaces
as well as pinned SymPy. An exact separating specialization is
`h(u, v) = u**2*v**2`: the original composition becomes `x*z`, so its
mixed partial is `1`. The malformed result at `x=z=1` instead becomes
`0` when its stray free argument is set to zero, since the mixed
partial of `h` is `4*u*v`. The seed-883 replay also reverses the order of
the two differentiations without changing the expected result.

The leak was also reproduced on the `hunt-hard-2` base and fixed there
by combining the two independent dummy bindings before evaluating the
nested partial. The seed-2819 replay independently enclosed the derivative
of the concrete `hh` above with a two-dimensional finite-difference stencil
on a certified analytic polydisc. Tests cover both differentiation orders
and translated square-root arguments.
