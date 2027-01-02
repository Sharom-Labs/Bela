# Integration with parameters fills the memory, or raises `PolynomialError`

```python
>>> ratint((p*x**3 + q*x + r)/((x + 2)*(b*x**2 + a)), x)     # doesn't return
>>> integrate((x**2*log(x)**2 + 2*x*log(x)**2 + 3*x*log(x) - 3)
...           /(x**2*log(x)**2 + x*log(x)**2 + 3*x*log(x)), x)
PolynomialError: 1/(x**3 + 2*x**2 + x) contains an element of the set of generators.
```

In the first, `ratint_logpart` factors a resultant whose coefficients are
expressions in `a`, `b`, `p`, `q`, and `r`. Its polynomial remainder sequence
expands powers of long sums, and one such power can have more terms than the
memory holds. In the second, the Risch algorithm divides coefficients that
are expressions, the quotient doesn't cancel, and `Poly` raises. `integrate`
catches only `NotImplementedError` there, although the methods after it have
an answer.

sympy-Bela limits the work of each method, and of all together. The limit counts
steps and the size of what they make (the terms of a power before any of them
is made), so it is the same on every machine. `ratint` past its limit
starts again with rational functions of the parameters as coefficients, whose
quotients cancel, and gives the first antiderivative at once. A method that is
past its limit or raises `PolynomialError` is followed by the next one, as one
that finds nothing is: the second integral is

```python
x + log(x*log(x) + log(x) + 3) - log(log(x))
```

An integral for which no method finishes stays unevaluated. With `risch=True`
the error of the Risch algorithm is raised as before.
