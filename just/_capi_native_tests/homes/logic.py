HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {
        **dict.fromkeys(
            (
                "Boolean",
                "BooleanAtom",
                "BooleanFunction",
                "BooleanTrue",
                "BooleanFalse",
                "Exclusive",
                "Xnor",
                "simplify_univariate",
            ),
            "logic.boolalg",
        )
    }
)

HOMES["load"] = "logic.utilities.dimacs"

HOMES["conjuncts"] = "logic.boolalg"

HOMES["disjuncts"] = "logic.boolalg"

HOMES["to_int_repr"] = "logic.boolalg"

HOMES["ANFform"] = "logic.boolalg"

MODULE_OPS.update(
    {
        "dpll2.dpll_satisfiable": "logic.algorithms.dpll2",
        "dpll.dpll_satisfiable": "logic.algorithms.dpll",
        **{
            f"dpll.{f}": "logic.algorithms.dpll"
            for f in (
                "dpll",
                "dpll_int_repr",
                "find_pure_symbol",
                "find_pure_symbol_int_repr",
                "find_unit_clause",
                "find_unit_clause_int_repr",
                "unit_propagate",
                "unit_propagate_int_repr",
                "pl_true_int_repr",
            )
        },
    }
)
