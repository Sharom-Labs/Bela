# `manualintegrate`'s trig substitution compares non-real coefficients with 0

The CAS integration benchmark includes this example as Welz #11.
`trig_substitution_rule` matches `a + b*x**2`
and tests `(a.is_number and a > 0) or a.is_positive`. For a non-real
number such as `a = -I` (from `sqrt(x**2 - I)`) the comparison raises, so
`integrate` itself fails on valid input:

```python
>>> integrate(1/((x + 1)**2*sqrt(x**2 - I)), x)
TypeError: Invalid comparison of non-real -I
```

A non-real number is neither positive nor negative, so the rule doesn't
apply. sympy-Bela skips the comparison for such coefficients and goes on to the
next rule and method; this integral stays unevaluated (no method finds
its closed form), as does Welz #11 (the same integrand with `x**2 + I`
added).

The same happens when a step divides by 0 in one branch of an intermediate
result, so that the coefficient is `zoo` or NaN, or when the integrand itself
has an infinite coefficient, as in `integrate(besseli(0, zoo*x), x)`:

```python
>>> integrate(log(c*x**n)*log(1 + f*x**m)/x, x)
TypeError: Invalid comparison of non-real zoo
```

Neither has a sign, so Bela goes on here too. Where no other rule finds an
antiderivative, the result is the unevaluated `Integral`, or `nan` for an
integrand such as `log(zoo*x + x**2/k)` that has no finite value.

For this integral the search would go on trying rewriting, substitution, and
integration by parts on each other's results. Bela stops the search for one
antiderivative after 1,000 steps. The integrals of the test suite that need the
most take about 500.
