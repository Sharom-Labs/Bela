"""Reviewed native reference corrections: solvers. Pure-moved from the shared ledger."""

from _native_case_types import E

CORRECTIONS = {
    # At y=0 the equation is -1=0, not a root at zoo. The list [1/y]
    # is only a generic answer; exclude affects variable selection, not y's domain.
    ("solve", repr([E("x*y - 1"), E("x")]), repr({"exclude": [E("y")]})): (
        "[1/y]",
        "[Piecewise((1/y, Ne(y, 0)))]",
        "docs/known-differences/affine-solve-divides-by-a-vanishing-parameter.md",
    ),
}

CORRECTIONS.update(
    {
        # The reviewed #27686 progress invariant is pinned in ode_factorable_adoptions.
        (
            "classify_ode",
            repr([E("f(x).diff(x, 2) + 3*f(x).diff(x) + 2*f(x) - 4")]),
            "{}",
        ): (
            "('factorable', 'nth_linear_constant_coeff_undetermined_coefficients', 'nth_linear_constant_coeff_variation_of_parameters', 'nth_linear_constant_coeff_variation_of_parameters_Integral')",
            "('nth_linear_constant_coeff_undetermined_coefficients', 'nth_linear_constant_coeff_variation_of_parameters', 'nth_linear_constant_coeff_variation_of_parameters_Integral')",
            "docs/known-differences.md#adopted-master-corrections-ode-factorization-progress",
        ),
    }
)

CORRECTIONS.update(
    {
        ("solve_riccati", "['f(x)', 'x', 0, 0, 1]", "{}"): (
            ("AttributeError", "'int' object has no attribute 'diff'"),
            "[Eq(f(x), -1/(_C1 + x))]",
            "docs/known-differences.md#riccati-numeric-coefficient-coercion",
        ),
    }
)

CORRECTIONS.update(
    {
        ("solve_riccati", "['f(x)', 'x', 0, 0, 1]", "{'gensol': True}"): (
            ("AttributeError", "'int' object has no attribute 'diff'"),
            "[Eq(f(x), -1/(_C1 + x))]",
            "docs/known-differences.md#riccati-numeric-coefficient-coercion",
        ),
    }
)

# Preserve the already adopted master #29369 correction while moving linprog
# onto the shared table. Each frozen 1.14 failure is checked fail-closed.
for _objective in [[1], [1, 2], [-1]]:
    for _kwargs in [{}, {"bounds": None}, {"bounds": (0, None)}]:
        CORRECTIONS[("linprog", repr([_objective]), repr(_kwargs))] = (
            ("ValueError", "must give A and B"),
            (
                "UnboundedLPError",
                "\nObjective function can assume arbitrarily large values!",
            )
            if _objective == [-1]
            else repr((0, [0] * len(_objective))),
            "docs/known-differences.md#adopted-master-corrections-simplex-feasibility-and-empty-constraints",
        )

CORRECTIONS.update(
    {
        # sin(x) > 0 holds on (2*n*pi, 2*n*pi + pi) for every integer n, not
        # only on the first period: x = 5*pi/2 is a solution.
        (
            "solve_univariate_inequality",
            repr([E("sin(x)>0"), E("x")]),
            repr({"relational": False}),
        ): (
            "Interval.open(0, pi)",
            "ImageSet(Lambda(((_t, _n),), 2*_n*pi + _t), ProductSet(Interval.open(0, pi), Integers))",
            "docs/known-differences/periodic-inequalities-are-cut-to-one-period.md",
        ),
    }
)
