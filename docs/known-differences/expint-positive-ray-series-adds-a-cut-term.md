# `expint` series on the positive ray adds a cut term

SymPy 1.14 includes `-I*pi*z**3/6` in the series for `expint(4, z)`
as `z` approaches zero from the right. The defining integral is real
for positive real `z`. In particular the recurrence
`n*expint(n+1, z) = exp(-z) - z*expint(n, z)` gives
`expint(4, z) = (2 - z + z**2)*exp(-z)/6 - z**3*expint(1, z)/6`.
On the positive ray, `expint(1, z)` starts with `-EulerGamma - log(z)`,
not with an imaginary constant. sympy-Bela obtains the cubic term from this
recurrence on the principal sheet.
