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
apply. bela skips the comparison for such coefficients and goes on to the
next rule and method; this integral stays unevaluated (no method finds
its closed form), as does Welz #11 (the same integrand with `x**2 + I`
added).
