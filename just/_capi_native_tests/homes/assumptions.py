HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {"CommonHandler": "assumptions.handlers.common", "satask": "assumptions.satask"}
)

HOMES["test_closed_group"] = "assumptions.handlers.common"

HOMES.update(
    dict.fromkeys(
        ("BM_elements", "MS_elements", "MatMul_elements"),
        "assumptions.handlers.matrices",
    )
)

MODULE_OPS.update(
    {
        "allargs": "assumptions.sathandlers",
        "anyarg": "assumptions.sathandlers",
        "exactlyonearg": "assumptions.sathandlers",
        "get_known_facts": "assumptions.facts",
        "get_number_facts": "assumptions.facts",
        "get_matrix_facts": "assumptions.facts",
        "extract_pred_from_old_assum": "assumptions.lra_satask",
    }
)

MODULE_OPS.update(
    {
        "refine_Pow": "assumptions.refine",
        "refine_abs": "assumptions.refine",
        "refine_arg": "assumptions.refine",
        "refine_atan2": "assumptions.refine",
        "refine_im": "assumptions.refine",
        "refine_re": "assumptions.refine",
        "refine_sign": "assumptions.refine",
        "refine_matrixelement": "assumptions.refine",
        "ask_all": "assumptions.handlers.common",
        "ask_any": "assumptions.handlers.common",
        "ask_full_inference": "assumptions.facts",
        "is_extended_nonnegative": "assumptions.wrapper",
        "is_extended_real": "assumptions.wrapper",
        "is_infinite": "assumptions.wrapper",
    }
)
