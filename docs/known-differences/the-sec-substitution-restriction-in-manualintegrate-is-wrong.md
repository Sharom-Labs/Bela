# Domain conditions for the secant substitution in `manualintegrate`

Stewart #323 illustrates how the domain condition affects this substitution.
`trig_substitution_rule` substitutes `x = c*sec(theta)` for `b*x**2 - a`,
replaces `sqrt(sec(theta)**2 - 1)` by `tan(theta)` and maps back with
`theta = acos(c/x)`. That holds for `x > c` (`0 < theta < pi/2`), but the
rule attaches the sine case's restriction `(x > -c) & (x < c)`:

```python
>>> manualintegrate(sqrt(16*x**2 - 9)/x, x)
Piecewise((sqrt(16*x**2 - 9) - 3*acos(3/(4*x)), (x > -3/4) & (x < 3/4)))
>>> integrate(x*log(x)/sqrt(x**2 - 1), x)
sqrt(x**2 - 1)*log(x) - Piecewise((sqrt(x**2 - 1) - acos(1/x), (x > -1) & (x < 1)))
```

Inside the stated condition the first is wrong at `x = -5/13` (relative
error 1.584) and `x = -1/13` (1.979); the second at `x = -1/11` (0.990) and
`x = -5/13` (0.913). Both are right for every tested `x > c` (and happen to
be right for `0 < x < c` too). sympy-Bela uses the restriction `x > c` for
manual secant substitution. Default `integrate` no longer uses that
partial real chart for the second example: writing `S = sqrt(x**2 - 1)`,
it returns `S*(log(x) - 1) + atan(S)`. Since `S' = x/S` and
`1 + S**2 = x**2`, its derivative is `x*log(x)/S`. The inverse tangent
introduces no new cut: its cuts require `S` to be imaginary with
`|S| >= 1`, on the existing cut of the square root.
