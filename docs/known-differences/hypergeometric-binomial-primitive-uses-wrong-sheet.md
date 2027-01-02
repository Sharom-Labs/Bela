# Branch selection in a hypergeometric binomial primitive

SymPy 1.14.0 and the sympy-Bela strict profile return
`x*exp(I*pi/3)*hyper((-1/3, 1/2), (3/2,), x**2)` for the integral of
`(x**2 - 1)**(1/3)` with unrestricted `x`. This was minimized from
`9_Blake_problems/BlakeProblems#1695` (`x**10*(x**3-1)**(1/3)`).

The derivative of the hypergeometric primitive is
`exp(I*pi/3)*(1-x**2)**(1/3)` on the continuation from the disk about zero.
The identity follows by differentiating the hypergeometric power series
and continuing it away from its cut. On `Re(x) > 1, Im(x) < 0`,
`x**2 - 1` has negative imaginary part, so
`Arg(1-x**2) = Arg(x**2-1) + pi`. The resulting derivative is
`exp(2*I*pi/3)*(x**2-1)**(1/3)`, not the integrand. Arb separated the
residual from zero on a neighbourhood of `2620/1067 - 193*I/679`.

The [three adopted binomial corrections](indefinite-binomial-powers-use-the-wrong-real-sheet.md)
use two cut-free hypergeometric charts outside strict Python. The larger
suite moments are not covered by this correction.
