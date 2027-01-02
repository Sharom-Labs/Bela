# Partial differential equations

`pdsolve` solves one equation for a function of two or more variables:

```python
from sympy_bela.sympy import *

x, y, t, a, k = symbols("x y t a k")
u, f, g = symbols("u f g", cls=Function)
U = u(x, y)
print(pdsolve(U.diff(x) + U * U.diff(y)))
print(pdsolve(U.diff(x, 2) - 4 * U.diff(y, 2)))
```
```text
Eq(u(x, y), F(x*u(x, y) - y))
Eq(u(x, y), F(2*x + y) + G(2*x - y))
```

`F`, `G`, `H`, and so on are arbitrary functions. A solution can also be a relation
that `u(x, y)` satisfies, as the first one here.

## What it solves

| Equations | Hint |
|---|---|
| Linear, first order, two variables | SymPy's hints, such as `1st_linear_constant_coeff` |
| Linear and quasilinear, first order, two and more variables | `1st_quasilinear_characteristics` |
| Nonlinear, first order: two variables, and some equations in more | `1st_nonlinear_complete_integral` |
| Linear with constant coefficients, two variables, where the operator is a product of first-order factors | `nth_linear_constant_coeff_factored` |
| Linear, second order, where each derivative contains the same variable, as in `x*u_xy + 2*u_y = y**2` | `2nd_linear_reduction_of_order` |
| Heat, wave, and Laplace equations with conditions at the ends of an interval | `2nd_linear_constant_coeff_separation` |

You don't need a hint: `pdsolve` tries SymPy's method first, and then its own.
`classify_pde` lists the hints for an equation, except the last one, which depends on
the conditions.

Not every equation of these kinds has a solution that `pdsolve` finds. It then
raises `NotImplementedError`.

## Several solutions

Where there are several solutions, `pdsolve` returns a list. SymPy's `pdsolve` always
returns one equation. A nonlinear equation gets complete integrals, with the constants
`C1`, `C2`, and so on, one for each variable. They are not the general solution.

```python
print(pdsolve(U.diff(x) ** 2 + U.diff(y) ** 2 - 9))
```
```text
[Eq(u(x, y), C1*x + C2 - y*sqrt(9 - C1**2)), Eq(u(x, y), C1*x + C2 + y*sqrt(9 - C1**2))]
```

## Initial data

`ics=` takes the same notation as in `dsolve`. For the first order, give `u` on a line
or a curve, such as `u(x, 0)` or `u(x, 2*x)`:

```python
print(pdsolve(U.diff(x) + 2 * U.diff(y) - U, ics={u(x, 0): x**2}))
```
```text
Eq(u(x, y), (2*x - y)**2*exp(y/2)/4)
```

For the wave equation, give also the derivative there, with `Subs`. The data can
be arbitrary functions:

```python
V = u(x, t)
wave = V.diff(t, 2) - a**2 * V.diff(x, 2)
start = {u(x, 0): f(x), Subs(V.diff(t), t, 0): g(x)}
print(pdsolve(wave, V, ics=start))
```
```text
Eq(u(x, t), f(-a*t + x)/2 + f(a*t + x)/2 + Integral(g(x), (x, -a*t + x, a*t + x))/(2*a))
```

## Conditions at the ends of an interval

The heat, wave, and Laplace equations take conditions at both ends of an interval: `u`
is zero there, or its derivative is, written with `Subs`. The other data are the
start values for the heat and wave equations, and the values on the other two sides of
the rectangle for the Laplace equation.

```python
heat = V.diff(t) - k * V.diff(x, 2)
ends = {u(0, t): 0, u(1, t): 0}
print(pdsolve(heat, V, ics={**ends, u(x, 0): x * (1 - x)}))
print(pdsolve(heat, V, ics={**ends, u(x, 0): 3 * sin(2 * pi * x)}))
```
```text
Eq(u(x, t), Sum(4*(1 - (-1)**n)*exp(-pi**2*k*n**2*t)*sin(pi*n*x)/(pi**3*n**3), (n, 1, oo)))
Eq(u(x, t), 3*exp(-4*pi**2*k*t)*sin(2*pi*x))
```

## What is checked

sympy-Bela puts each solution into the equation, at points where the variables have either
sign, with concrete functions for the arbitrary ones and constants of either sign.
It does not return a solution that fails at one of these points. This is a numerical
check, not a proof.

For a solution with an integral, Bela first puts the solution in with symbols. If all
terms cancel, it doesn't compare values at points. Such an integral can have no value at
some points: `Integral(1/s, (s, -1, x))` has none for positive `x`, where the path
crosses the pole at 0. Bela doesn't look for such poles, so check the integrals of an
answer before you use its values. For a solution without an integral, the terms have to
cancel only where the points don't decide.

The check has no numbers for some functions, such as `totient`, and too few digits for
some very large coefficients. SymPy's methods then return their solution unchecked;
Bela's own methods return none.

Initial data are checked in the same way, where they are real numbers, and all of them
have to hold.

For an infinite `Sum`, Bela checks the first three terms in the equation and at the
ends, and compares coefficients in closed form with numerical integrals for the first
four `n`. It does not check that the sum converges.

## What it refuses

`pdsolve` raises `NotImplementedError` for these, among others:

- equations outside the table, such as `u_xy = u`;
- a solution that holds for a part of its constants or variables only, as it finds
  for `sqrt(u_x) + sqrt(u_y) = 2*x`;
- one of SymPy's hints whose answer fails the check, where `pdsolve` without a hint may
  have a solution (with `hint="all"` the error is the entry for that hint);
- initial data for nonlinear equations that are not quasilinear, and with SymPy's hints;
- data that the solution meets in part only, such as `u(x, 0) = x` for
  `y*u_x - x*u_y = 0`, where `sqrt(x**2 + y**2)` is right for positive `x`;
- data on a characteristic, such as `u(x, x)` for `u_x + u_y = 0`;
- values other than zero at the ends of the interval, and a source term together with
  conditions at the ends.

Data in another form, such as `u(0, 0)`, give a `ValueError`.
