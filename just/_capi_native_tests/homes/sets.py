HOMES = {}
MODULE_OPS = {}

MODULE_OPS.update(
    {
        "normalize_theta_set": "sets.fancysets",
        "set_add": "sets.sets",
        "set_div": "sets.sets",
        "set_mul": "sets.sets",
        "set_pow": "sets.sets",
        "set_sub": "sets.sets",
        "simplify_intersection": "sets.sets",
        "simplify_union": "sets.sets",
        "is_function_invertible_in_set": "sets.sets",
    }
)

HOMES.update({"Ordinal": "sets.ordinals", "ComplexRegion": "sets.fancysets"})
