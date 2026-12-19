"""Documentation-only native API additions for ``sympy.solvers``."""

RETURNED_CLASSES = {
    "sympy.solvers.ode.single": ("SingleODEProblem",),
}
PRIVATE_FUNCTIONS = {
    "sympy.solvers.ode.single": (
        "SingleODEProblem",
        "SingleODEProblem.order",
        "SingleODEProblem._get_eq_preprocessed",
        "SingleODEProblem.eq_preprocessed",
        "SingleODEProblem.eq_expanded",
        "SingleODEProblem.eq_high_order_free",
        "SingleODEProblem.is_autonomous",
        "SingleODESolver._matches",
        "SingleODESolver._get_general_solution",
    ),
}
