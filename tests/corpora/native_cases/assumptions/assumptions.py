"""Reviewed shared-API cases: assumptions."""

from _native_case_types import (
    E,
    T,
)

CASES = [
    # Round 7B: assumptions (ask, refine), solvers, rewrite, dummy_eq,
    # printing.
    ("ask", [E("Q.rational(pi)")], {}),
    ("ask", [E("Q.even(x*y)"), E("Q.even(x) & Q.integer(y)")], {}),
    ("ask", [E("Q.prime(4*x)"), E("Q.integer(x)")], {}),
    ("ask", [E("Q.integer(x)"), E("Q.even(x) & Q.odd(x)")], {}),
    ("ask", [E("Q.positive(x)")], {}),
    ("ask", [E("Q.positive(x)"), True, [E("Q.positive(x)")]], {}),
    ("ask", [E("Q.positive(x)")], {"context": [E("Q.negative(x)")]}),
    ("ask", [E("x + 1")], {}),
    ("ask", [E("Q.real(x)"), E("x + 1")], {}),
    ("ask", [], {}),
    ("refine", [E("sqrt(x**2)"), E("Q.real(x)")], {}),
    ("refine", [E("sqrt(x**2)"), E("Q.positive(x)")], {}),
    ("refine", [E("Abs(x)"), E("Q.negative(x)")], {}),
    ("refine", [2], {}),
    ("refine", [T("x")], {}),
    ("ask", [E("x > 0"), E("x > 1")], {}),
    ("ask", [E("x > 1"), E("x > 0")], {}),
    ("ask", [E("Eq(x, x)")], {}),
    ("refine", [E("Abs(x)"), E("x > 0")], {}),
    ("refine", [E("sqrt(x**2)")], {}),
    # round 8B: satask, quantum entry points, predicates and logic in C
    ("satask", [E("Q.zero(Abs(x))"), E("Q.zero(x)")], {}),
    ("satask", [E("Q.positive(x)")], {}),
    ("satask", [E("Q.positive(x**2)"), E("Q.real(x) & ~Q.zero(x)")], {}),
    ("satask", [E("Q.even(x) | Q.odd(x)"), E("Q.integer(x)")], {}),
    ("satask", [E("Q.positive(x)"), E("Q.negative(x)")], {}),
    ("satask", [E("Q.integer(x)")], {"use_known_facts": False}),
    ("satask", [], {}),
    ("satask", [E("Q.real(x)")], {"foo": 1}),
    ("ask", [E("Q.real(x) | Q.imaginary(x)"), E("Q.complex(x)")], {}),
    ("ask", [E("~Q.positive(x)"), E("Q.negative(x)")], {}),
    ("refine", [E("Abs(x)"), E("Q.positive(x) & Q.real(x)")], {}),
]
