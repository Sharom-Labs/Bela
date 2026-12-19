HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {
        "reps_toposort": "simplify.cse_main",
        "cse_separate": "simplify.cse_main",
        "cse_release_variables": "simplify.cse_main",
        "preprocess_for_cse": "simplify.cse_main",
        "postprocess_for_cse": "simplify.cse_main",
        "is_algebraic": "simplify.sqrtdenest",
        "is_sqrt": "simplify.sqrtdenest",
        "nc_simplify": "simplify.simplify",
        "inversecombine": "simplify.simplify",
        "nthroot": "simplify.simplify",
        "clear_coefficients": "simplify.simplify",
        "dotprodsimp": "simplify.simplify",
        "rad_rationalize": "simplify.radsimp",
        "split_surds": "simplify.radsimp",
        "collect_sqrt": "simplify.radsimp",
        "collect_abs": "simplify.radsimp",
        "futrig": "simplify.trigsimp",
        "trigsimp_old": "simplify.trigsimp",
        "trigsimp_groebner": "simplify.trigsimp",
    }
)

HOMES.update(
    dict.fromkeys(
        (
            "TR0",
            "TR1",
            "TR2",
            "TR2i",
            "TR3",
            "TR4",
            "TR5",
            "TR6",
            "TR7",
            "TR8",
            "TR9",
            "TR10",
            "TR10i",
            "TR11",
            "TR12",
            "TR12i",
            "TR13",
            "TR14",
            "TR15",
            "TR16",
            "TR22",
            "TR111",
            "TRmorrie",
            "TRpower",
            "L",
            "sincos_to_sum",
            "trig_split",
            "as_f_sign_1",
        ),
        "simplify.fu",
    )
)

HOMES["sum_add"] = "simplify.simplify"

HOMES["product_mul"] = "simplify.simplify"

HOMES["hyperexpand_special"] = "simplify.hyperexpand"

for _hyper_method in (
    "Hyper_Function.build_invariants",
    "Hyper_Function.difficulty",
    "G_Function.compute_buckets",
):
    HOMES[_hyper_method] = "simplify.hyperexpand"

MODULE_OPS["factor_sum"] = "simplify.simplify"

MODULE_OPS["sub_pre"] = "simplify.cse_opts"

MODULE_OPS["sub_post"] = "simplify.cse_opts"

MODULE_OPS["numer_expand"] = "simplify.radsimp"

MODULE_OPS["denom_expand"] = "simplify.radsimp"

MODULE_OPS["fraction_expand"] = "simplify.radsimp"

MODULE_OPS["sqrt_depth"] = "simplify.sqrtdenest"

MODULE_OPS["sqrt_biquadratic_denest"] = "simplify.sqrtdenest"
