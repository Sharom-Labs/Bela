# ODE solutions in closed form where SymPy has a series

For a linear equation of the second order with rational coefficients, SymPy
1.14.0 gives a power series when none of its methods for a closed form
matches. sympy-Bela decides with Kovacic's algorithm whether there is a solution in
closed form, and gives it. The method has the hint `2nd_linear_kovacic`, before
the hints of the series.

| Equation | Solution |
| --- | --- |
| `y'' + x*y' + y = 0` | `(C1 + C2*erfi(sqrt(2)*x/2))*exp(-x**2/2)` |
| `x**2*y'' - x**2*y' + (x**2 - 2)*y = 0` | `sqrt(3*x**2 + 4)*(C1*sin(t) + C2*cos(t))*exp(x/2)/x` with `t = sqrt(3)*x/2 - atan(sqrt(3)*x/2)` |

Both solve their equation exactly: the residual simplifies to 0, and the
Wronskian isn't 0. The series are still there with
`hint="2nd_power_series_ordinary"` and `hint="2nd_power_series_regular"`. The
options `x0` and `n` have a meaning only for these.

`just/reference/sympy_adoptions.py` asks for the series by its hint in
`test_2nd_power_series_ordinary` and `test_2nd_power_series_regular` of
`solvers/ode/tests/test_ode.py`, and adds the new hint to one expected
classification.
