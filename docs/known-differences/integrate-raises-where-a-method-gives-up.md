# `integrate` raises where one of its methods gives up

```python
>>> b = exp(Rational(3, 4))
>>> integrate((x + exp(x))/expand(((b - 1)*exp(x) + 2)**2), x)
PolynomialError: ... is not an element of K[_t0, 1/_t0].
>>> integrate(exp(x/log(x**2 + 1))*log(x)/log(x**2 + 1), x)
TypeError: '>' not supported between instances of 'Poly' and 'int'
```

The Risch algorithm converts expressions that it has built itself to
polynomials or to elements of a ring. Where that fails, a conversion raises,
or returns `None` and the next step fails on that. The integrands are fine,
but `integrate` goes on to its next method only after a `NotImplementedError`.

In sympy-Bela the next method follows, and an integral that none of them finds stays
unevaluated, as both of these do. The same holds where a number in a step is
too large to evaluate, and where the constant that joins the pieces of a
`Piecewise` antiderivative can't be found. With `risch=True` the error is
raised as before, and so it is for an integrand with an infinite part, such as
`1/(exp(x) + k**oo)`.
