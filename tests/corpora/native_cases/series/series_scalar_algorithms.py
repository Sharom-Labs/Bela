"""Scalar series algorithms and their owned lazy iterators."""

from _native_case_types import E

CASES = [
    ("finite_diff", [E("x**2"), E("x")], {}),
    ("finite_diff", [E("x**3+3*x"), E("x"), 2], {}),
    ("finite_diff", [E("x**2"), E("x"), None], {}),
    ("finite_diff_kauers", [E("Sum(k, (k, 1, n))")], {}),
    ("finite_diff_kauers", [E("Sum(1/k, (k, 1, n))")], {}),
    ("richardson", [E("(1+1/k)**k"), E("k"), 5, 3], {}),
    ("shanks", [E("Sum((-1)**(j+1)/j, (j,1,k))"), E("k"), 5], {}),
    ("approximants", [[1, 1, 1, 1], E("x")], {}),
    ("approximants", [[1, 1, 2, 3, 5, 8]], {}),
    ("difference_delta", [E("n**3"), E("n")], {}),
    ("difference_delta", [E("n**3"), E("n"), 2], {}),
    ("difference_delta", [E("n**3"), E("n"), None], {}),
    ("limit_seq", [E("(5*n**3+3*n**2+4)/(3*n**3+4*n-5)"), E("n")], {}),
    ("limit_seq", [1], {}),
    ("dominant", [E("5*n**3+4*n**2+n+1"), E("n")], {}),
    ("Order.contains", [E("O(x**2)"), E("x**3")], {}),
    ("Order.contains", [E("O(x**2)"), E("x")], {}),
    ("Order.as_expr_variables", [E("O(x**2)"), None], {}),
    ("Order.as_expr_variables", [E("O(x**2)"), [(E("y"), 0)]], {}),
    ("rational_algorithm", [E("1/(1-x)"), E("x"), E("k")], {}),
    ("rational_algorithm", [E("x/(1-x)**2"), E("x"), E("k")], {}),
    ("rational_independent", [[E("x"), E("2*x"), E("x**2")], E("x")], {}),
    ("hyper_algorithm", [E("exp(x)"), E("x"), E("k")], {}),
    ("rsolve_hypergeometric", [E("exp(x)"), E("x"), E("k+1"), 1, E("k"), 1], {}),
    ("rsolve_hypergeometric", [E("exp(x)"), E("x"), E("-1"), E("k+1"), E("k"), 1], {}),
    (
        "rsolve_hypergeometric",
        [E("log(1+x)"), E("x"), E("k**2"), E("k*(k+1)"), E("k"), 1],
        {},
    ),
]
