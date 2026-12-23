# manualintegrate compares NaN coefficients with 0

`integrate(log(c*x**n)*log(1 + f*x**m)/x, x)` raises
`TypeError: Invalid NaN comparison` in SymPy 1.14.0. A step of
`manualintegrate` divides by 0 in one branch of an intermediate result, so
`trig_substitution_rule` matches a NaN coefficient and asks whether it is
positive. The same error comes from `integrate(besseli(0, zoo*x), x)`, where
the user's own coefficient is infinite.

NaN is neither positive nor negative, so in bela the rule does not apply and
the search goes on. Where no other rule finds an antiderivative, the result is
the unevaluated `Integral`, or `nan` for an integrand such as
`log(zoo*x + x**2/k)` that has no finite value.

The search for the first integral would then try rewriting, substitution, and
integration by parts on each other's results without a useful end. Bela stops
the search for one antiderivative after 1,000 steps. The integrals of the test
suite that need the most take about 500.
