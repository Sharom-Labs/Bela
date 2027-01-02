# A substitution keeps the claim of a `NonElementaryIntegral`

```python
>>> i = risch_integrate(exp(a*x**2 + x), x)
>>> i.subs(a, 0)          # NonElementaryIntegral(exp(x), x)
```

A `NonElementaryIntegral` claims that its integrand has no elementary
antiderivative. For general values of `a` that is right here, but for `a = 0`
the integrand is `exp(x)`, its own antiderivative. SymPy rebuilds the changed
integral with the class of the old one, so the false claim stays. The same
happens in `xreplace`, in a derivative with respect to a parameter, and in
whatever else calls `e.func(*args)`.

In sympy-Bela an integral that is changed is a plain `Integral`, which makes no claim.
Only a new name for a symbol keeps the class: `i.subs(a, b)` is a
`NonElementaryIntegral`. So `e.func` of one is `Integral`.

SymPy's `test_NonElementaryIntegral` asserts that the class stays when `log(x)`
is put in for a symbol in `NonElementaryIntegral(x**x*t0, x)`. The claim happens to
be true there. `integrate` of the result proves it again.

## Equality

`NonElementaryIntegral(f, x) == Integral(f, x)` is `True` in Bela, with equal
hashes, and `False` in SymPy. Both stand for the same antiderivative, and the class
only says what is known about it. Plain `integrate` in Bela looks for the proof by
itself, where SymPy does so only with `risch=True` or in one of its methods. Without
the equality, `integrate(f, x) == Integral(f, x)` and
`integrate(f, x) - Integral(f, x)` would depend on whether there is a proof. Use
`is_elementary` to tell the two apart: it is `False` with the claim, and else `None`.
