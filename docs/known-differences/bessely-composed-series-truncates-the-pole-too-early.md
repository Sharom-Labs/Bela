# A composed `bessely` series truncates the pole too early

In `bessely(1, sin(x)).series(x, n=4)`, SymPy 1.14 replaces the pole
`-2/(pi*sin(x))` by `-1/(pi*(x/2 - x**3/12))`. To preserve the cubic
coefficient, the denominator needs the quintic term `x**5/240`:
inverting a series with a simple zero lowers the order of its error
by two. Omitting that term changes the answer by `x**3/(60*pi)`,
which is not absorbed by `O(x**4*log(x))`. sympy-Bela keeps the extra term
in the denominator.
