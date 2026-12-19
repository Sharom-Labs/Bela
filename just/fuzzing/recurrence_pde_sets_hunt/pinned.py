"""Run both bug witnesses on the pinned, unpatched SymPy."""

# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0"]
# ///
import sympy as s
from sympy.solvers.recurr import rsolve_poly

assert s.__version__ == "1.14.0"
n, p, q = s.symbols("n p q")
y = p * n + q
residual = s.Poly(s.expand((n + 1) * y.subs(n, n + 1) - y - n**2), n)
assert residual.all_coeffs() == [p - 1, p + q, p]
# Positive degree k raises the degree to k+1, so degree 1 is forced.
# The leading and constant coefficients force p=1 and p=0 respectively.
got = rsolve_poly([-1, n + 1], n**2, n)
assert (
    got is not None
    and s.expand((n + 1) * got.subs(n, n + 1) - got - n**2).subs(n, 0) != 0
)
print("pinned polynomial ansatz:", got)
z = s.Symbol("z", real=True)
got = s.Complement(s.FiniteSet(z, 3, 6), s.FiniteSet(6)).subs(z, 6)
assert got == s.FiniteSet(3, 6)
assert {6, 3} - {6} == {3}
print("pinned specialized set:", got)

assert s.Poly(n * y - y.subs(n, n + 1) - 2 * n**2, n).all_coeffs() == [
    p - 2,
    q - p,
    -p - q,
]
for coefficients, rhs, kwargs in (
    ([-1, n + 1], n**2, {"symbols": True}),
    ([-1, n + 1], n**2 + 3, {"shift": 2}),
    ([n, -1], 2 * n**2, {}),
):
    bad = rsolve_poly(coefficients, rhs, n, **kwargs)
    assert bad is not None
    expr = bad[0] if kwargs.get("symbols") else bad
    assert (
        s.expand(sum(k * expr.subs(n, n + i) for i, k in enumerate(coefficients)) - rhs)
        != 0
    )

x, y = s.symbols("x y")
for raw, substitutions, left, right, wrong in (
    (
        s.Complement(s.FiniteSet(1, 2, x), s.FiniteSet(2, y)),
        {x: 2, y: 3},
        {1, 2},
        {2, 3},
        {1, 2},
    ),
    (s.Complement(s.FiniteSet(x, y), s.FiniteSet(x)), {x: 2, y: 2}, {2}, {2}, {2}),
):
    assert raw.subs(substitutions, simultaneous=True) == s.FiniteSet(*wrong)
    assert left - right != wrong
