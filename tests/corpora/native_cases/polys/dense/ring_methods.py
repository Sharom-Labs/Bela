"""Reviewed shared-API cases: polys/dense/ring_methods."""

from _native_case_types import (
    DP,
    RG,
    E,
    X,
)

CASES = [
    ("IPolys.dmp_add_term", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 1"), 2, 2], {}),
    (
        "IPolys.dmp_sub_term",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x**2 + x*y + 1"), 2, 2],
        {},
    ),
    ("IPolys.dup_lshift", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), 2], {}),
    ("IPolys.dup_rshift", [RG("ZZ[x]"), X("ZZ[x]", "x**4 + x**2"), 2], {}),
    ("IPolys.dup_rshift", [RG("ZZ[x]"), X("ZZ[x]", "x**4 + x**2 + 2"), 2], {}),
    ("IPolys.dup_abs", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1")], {}),
    ("IPolys.dmp_abs", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y - x")], {}),
    ("IPolys.dup_neg", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1")], {}),
    ("IPolys.dmp_neg", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y - x")], {}),
    ("IPolys.dup_add", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x - 2")], {}),
    (
        "IPolys.dmp_add",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y"), X("ZZ[x,y]", "x**2*y + x")],
        {},
    ),
    ("IPolys.dup_sub", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x - 2")], {}),
    (
        "IPolys.dmp_sub",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y"), X("ZZ[x,y]", "x**2*y + x")],
        {},
    ),
    (
        "IPolys.dup_add_mul",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x - 2"), X("ZZ[x]", "x + 2")],
        {},
    ),
    (
        "IPolys.dmp_add_mul",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + y"),
            X("ZZ[x,y]", "x"),
            X("ZZ[x,y]", "x + 2"),
        ],
        {},
    ),
    (
        "IPolys.dup_sub_mul",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x - 2"), X("ZZ[x]", "x + 2")],
        {},
    ),
    (
        "IPolys.dmp_sub_mul",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + y"),
            X("ZZ[x,y]", "x"),
            X("ZZ[x,y]", "x + 2"),
        ],
        {},
    ),
    ("IPolys.dup_mul", [RG("ZZ[x]"), X("ZZ[x]", "x - 2"), X("ZZ[x]", "x + 2")], {}),
    ("IPolys.dmp_mul", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 1"), X("ZZ[x,y]", "x")], {}),
    ("IPolys.dup_sqr", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1")], {}),
    ("IPolys.dmp_sqr", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y + y**2")], {}),
    ("IPolys.dup_pow", [RG("ZZ[x]"), X("ZZ[x]", "x - 2"), 3], {}),
    ("IPolys.dmp_pow", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 1"), 3], {}),
    (
        "IPolys.dup_pdiv",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_prem",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_pquo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "2*x - 2")],
        {},
    ),
    (
        "IPolys.dup_pquo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_pexquo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "2*x - 2")],
        {},
    ),
    (
        "IPolys.dup_pexquo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dmp_pdiv",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_prem",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_pquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2*y")],
        {},
    ),
    (
        "IPolys.dmp_pquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_pexquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2*y")],
        {},
    ),
    (
        "IPolys.dmp_pexquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dup_rr_div",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dmp_rr_div",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dup_ff_div",
        [RG("QQ[x]"), X("QQ[x]", "x**2 + 1"), X("QQ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dmp_ff_div",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2 + x*y"), X("QQ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dup_div",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_div",
        [RG("QQ[x]"), X("QQ[x]", "x**2 + 1"), X("QQ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_rem",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_rem",
        [RG("QQ[x]"), X("QQ[x]", "x**2 + 1"), X("QQ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_quo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_quo",
        [RG("QQ[x]"), X("QQ[x]", "x**2 + 1"), X("QQ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dup_exquo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x - 1")],
        {},
    ),
    (
        "IPolys.dup_exquo",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "2*x - 4")],
        {},
    ),
    (
        "IPolys.dmp_div",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_div",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2 + x*y"), X("QQ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_rem",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_rem",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2 + x*y"), X("QQ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_quo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_quo",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2 + x*y"), X("QQ[x,y]", "2*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_exquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "x + y")],
        {},
    ),
    (
        "IPolys.dmp_exquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2")],
        {},
    ),
    ("IPolys.dup_max_norm", [RG("ZZ[x]"), X("ZZ[x]", "-x**2 + 2*x - 3")], {}),
    ("IPolys.dmp_max_norm", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y - x - 3")], {}),
    ("IPolys.dup_l1_norm", [RG("ZZ[x]"), X("ZZ[x]", "2*x**3 - 3*x**2 + 1")], {}),
    ("IPolys.dmp_l1_norm", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y - x - 3")], {}),
    (
        "IPolys.dup_l2_norm_squared",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**3 - 3*x**2 + 1")],
        {},
    ),
    ("IPolys.dmp_l2_norm_squared", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y - x - 3")], {}),
    (
        "IPolys.dup_expand",
        [RG("ZZ[x]"), [X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x"), X("ZZ[x]", "2")]],
        {},
    ),
    (
        "IPolys.dmp_expand",
        [RG("ZZ[x,y]"), [X("ZZ[x,y]", "x**2 + y**2"), X("ZZ[x,y]", "x + 1")]],
        {},
    ),
    ("IPolys.dup_integrate", [RG("QQ[x]"), X("QQ[x]", "x**2 + 2*x"), 1], {}),
    ("IPolys.dup_integrate", [RG("QQ[x]"), X("QQ[x]", "x**2 + 2*x"), 2], {}),
    ("IPolys.dmp_integrate", [RG("QQ[x,y]"), X("QQ[x,y]", "x + 2*y"), 1], {}),
    ("IPolys.dmp_integrate", [RG("QQ[x,y]"), X("QQ[x,y]", "x + 2*y"), 2], {}),
    ("IPolys.dmp_integrate_in", [RG("QQ[x,y]"), X("QQ[x,y]", "x + 2*y"), 1, 0], {}),
    ("IPolys.dmp_integrate_in", [RG("QQ[x,y]"), X("QQ[x,y]", "x + 2*y"), 1, 1], {}),
    ("IPolys.dup_diff", [RG("ZZ[x]"), X("ZZ[x]", "x**3 + 2*x**2 + 3*x + 4"), 1], {}),
    ("IPolys.dup_diff", [RG("ZZ[x]"), X("ZZ[x]", "x**3 + 2*x**2 + 3*x + 4"), 2], {}),
    (
        "IPolys.dmp_diff",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y**2 + 2*x*y + 3*x + 2*y**2 + 3*y + 1"), 1],
        {},
    ),
    (
        "IPolys.dmp_diff",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y**2 + 2*x*y + 3*x + 2*y**2 + 3*y + 1"), 2],
        {},
    ),
    (
        "IPolys.dmp_diff_in",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y**2 + 2*x*y + 3*x + 2*y**2 + 3*y + 1"), 1, 0],
        {},
    ),
    (
        "IPolys.dmp_diff_in",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y**2 + 2*x*y + 3*x + 2*y**2 + 3*y + 1"), 1, 1],
        {},
    ),
    ("IPolys.dup_eval", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 2*x + 3"), 2], {}),
    ("IPolys.dmp_eval", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 3*x + y + 2"), 2], {}),
    (
        "IPolys.dmp_eval_in",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 3*x + y + 2"), 2, 0],
        {},
    ),
    (
        "IPolys.dmp_eval_in",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 3*x + y + 2"), 2, 1],
        {},
    ),
    (
        "IPolys.dmp_eval_tail",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 3*x + y + 2"), [2]],
        {},
    ),
    (
        "IPolys.dmp_eval_tail",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 3*x + y + 2"), [2, 2]],
        {},
    ),
    (
        "IPolys.dmp_diff_eval_in",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x*y**2 + 2*x*y + 3*x + 2*y**2 + 3*y + 1"),
            1,
            2,
            0,
        ],
        {},
    ),
    (
        "IPolys.dmp_diff_eval_in",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x*y**2 + 2*x*y + 3*x + 2*y**2 + 3*y + 1"),
            1,
            2,
            1,
        ],
        {},
    ),
    ("IPolys.dup_monic", [RG("ZZ[x]"), X("ZZ[x]", "3*x**2 + 6*x + 9")], {}),
    ("IPolys.dup_monic", [RG("QQ[x]"), X("QQ[x]", "3*x**2 + 4*x + 2")], {}),
    (
        "IPolys.dmp_ground_monic",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "3*x**2*y + 6*x**2 + 3*x*y + 9*y + 3")],
        {},
    ),
    (
        "IPolys.dmp_ground_monic",
        [RG("QQ[x,y]"), X("QQ[x,y]", "3*x**2*y + 8*x**2 + 5*x*y + 6*x + 2*y + 3")],
        {},
    ),
    ("IPolys.dup_content", [RG("ZZ[x]"), X("ZZ[x]", "6*x**2 + 8*x + 12")], {}),
    ("IPolys.dup_content", [RG("QQ[x]"), X("QQ[x]", "6*x**2 + 8*x + 12")], {}),
    (
        "IPolys.dmp_ground_content",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    (
        "IPolys.dmp_ground_content",
        [RG("QQ[x,y]"), X("QQ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    ("IPolys.dup_primitive", [RG("ZZ[x]"), X("ZZ[x]", "6*x**2 + 8*x + 12")], {}),
    ("IPolys.dup_primitive", [RG("QQ[x]"), X("QQ[x]", "6*x**2 + 8*x + 12")], {}),
    (
        "IPolys.dmp_ground_primitive",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    (
        "IPolys.dmp_ground_primitive",
        [RG("QQ[x,y]"), X("QQ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    (
        "IPolys.dup_extract",
        [
            RG("ZZ[x]"),
            X("ZZ[x]", "6*x**2 + 12*x + 18"),
            X("ZZ[x]", "4*x**2 + 8*x + 12"),
        ],
        {},
    ),
    (
        "IPolys.dmp_ground_extract",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "6*x*y + 12*x + 18"),
            X("ZZ[x,y]", "4*x*y + 8*x + 12"),
        ],
        {},
    ),
    ("IPolys.dup_mirror", [RG("ZZ[x]"), X("ZZ[x]", "x**3 + 2*x**2 - 4*x + 2")], {}),
    (
        "IPolys.dup_transform",
        [
            RG("ZZ[x]"),
            X("ZZ[x]", "x**2 - 2*x + 1"),
            X("ZZ[x]", "x**2 + 1"),
            X("ZZ[x]", "x - 1"),
        ],
        {},
    ),
    (
        "IPolys.dup_compose",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + x"), X("ZZ[x]", "x - 1")],
        {},
    ),
    (
        "IPolys.dmp_compose",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 2*x + y"), X("ZZ[x,y]", "y")],
        {},
    ),
    ("IPolys.dup_decompose", [RG("ZZ[x]"), X("ZZ[x]", "x**4 - 2*x**3 + x**2")], {}),
    (
        "IPolys.dup_sign_variations",
        [RG("ZZ[x]"), X("ZZ[x]", "x**4 - x**2 - x + 1")],
        {},
    ),
    (
        "IPolys.dup_half_gcdex",
        [
            RG("QQ[x]"),
            X("QQ[x]", "x**4 - 2*x**3 - 6*x**2 + 12*x + 15"),
            X("QQ[x]", "x**3 + x**2 - 4*x - 4"),
        ],
        {},
    ),
    (
        "IPolys.dup_gcdex",
        [
            RG("QQ[x]"),
            X("QQ[x]", "x**4 - 2*x**3 - 6*x**2 + 12*x + 15"),
            X("QQ[x]", "x**3 + x**2 - 4*x - 4"),
        ],
        {},
    ),
    (
        "IPolys.dup_invert",
        [RG("QQ[x]"), X("QQ[x]", "x**2 - 1"), X("QQ[x]", "2*x - 1")],
        {},
    ),
    (
        "IPolys.dup_invert",
        [RG("QQ[x]"), X("QQ[x]", "x**2 - 1"), X("QQ[x]", "x - 1")],
        {},
    ),
    (
        "IPolys.dup_inner_subresultants",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "x**2 - 1")],
        {},
    ),
    (
        "IPolys.dup_subresultants",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "x**2 - 1")],
        {},
    ),
    (
        "IPolys.dup_prs_resultant",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "x**2 - 1")],
        {},
    ),
    (
        "IPolys.dup_resultant",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), X("ZZ[x]", "x**2 - 1")],
        {},
    ),
    (
        "IPolys.dmp_zz_collins_resultant",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x + y + 2"), X("ZZ[x,y]", "2*x*y + x + 3")],
        {},
    ),
    (
        "IPolys.dmp_resultant",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "3*x**2*y - y**3 - 4"),
            X("ZZ[x,y]", "x**2 + x*y**3 - 9"),
        ],
        {},
    ),
    ("IPolys.dup_discriminant", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 2*x + 3")], {}),
    (
        "IPolys.dmp_discriminant",
        [RG("ZZ[x,y,z,t]"), X("ZZ[x,y,z,t]", "x**2*y + x*z + t")],
        {},
    ),
    (
        "IPolys.dup_rr_prs_gcd",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dup_ff_prs_gcd",
        [RG("QQ[x]"), X("QQ[x]", "x**2 - 1"), X("QQ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_rr_prs_gcd",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + 2*x*y + y**2"),
            X("ZZ[x,y]", "x**2 + x*y"),
        ],
        {},
    ),
    (
        "IPolys.dup_zz_heu_gcd",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_zz_heu_gcd",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + 2*x*y + y**2"),
            X("ZZ[x,y]", "x**2 + x*y"),
        ],
        {},
    ),
    (
        "IPolys.dup_inner_gcd",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_inner_gcd",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + 2*x*y + y**2"),
            X("ZZ[x,y]", "x**2 + x*y"),
        ],
        {},
    ),
    (
        "IPolys.dup_gcd",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_gcd",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + 2*x*y + y**2"),
            X("ZZ[x,y]", "x**2 + x*y"),
        ],
        {},
    ),
    (
        "IPolys.dup_rr_lcm",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dup_lcm",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), X("ZZ[x]", "x**2 - 3*x + 2")],
        {},
    ),
    (
        "IPolys.dmp_rr_lcm",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + 2*x*y + y**2"),
            X("ZZ[x,y]", "x**2 + x*y"),
        ],
        {},
    ),
    (
        "IPolys.dmp_lcm",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2 + 2*x*y + y**2"),
            X("ZZ[x,y]", "x**2 + x*y"),
        ],
        {},
    ),
    ("IPolys.dmp_content", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 6*x + 4*y + 12")], {}),
    (
        "IPolys.dmp_primitive",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    (
        "IPolys.dup_cancel",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**2 - 2"), X("ZZ[x]", "x**2 - 2*x + 1")],
        {},
    ),
    (
        "IPolys.dmp_cancel",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x**2 - 2"), X("ZZ[x,y]", "x**2 - 2*x + 1")],
        {},
    ),
    ("IPolys.dup_sqf_p", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 2*x + 1")], {}),
    ("IPolys.dup_sqf_p", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1")], {}),
    ("IPolys.dmp_sqf_p", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + 2*x*y + y**2")], {}),
    ("IPolys.dmp_sqf_p", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y**2")], {}),
    ("IPolys.dup_sqf_part", [RG("ZZ[x]"), X("ZZ[x]", "x**3 - 3*x - 2")], {}),
    (
        "IPolys.dmp_sqf_part",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**3 + 2*x**2*y + x*y**2")],
        {},
    ),
    (
        "IPolys.dup_sqf_list",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**5 + 16*x**4 + 50*x**3 + 76*x**2 + 56*x + 16")],
        {},
    ),
    (
        "IPolys.dup_sqf_list",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**5 + 16*x**4 + 50*x**3 + 76*x**2 + 56*x + 16")],
        {"all": True},
    ),
    (
        "IPolys.dup_sqf_list_include",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**5 + 16*x**4 + 50*x**3 + 76*x**2 + 56*x + 16")],
        {},
    ),
    (
        "IPolys.dup_sqf_list_include",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**5 + 16*x**4 + 50*x**3 + 76*x**2 + 56*x + 16")],
        {"all": True},
    ),
    (
        "IPolys.dmp_sqf_list",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**5 + 2*x**4*y + x**3*y**2")],
        {},
    ),
    (
        "IPolys.dmp_sqf_list",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**5 + 2*x**4*y + x**3*y**2")],
        {"all": True},
    ),
    (
        "IPolys.dmp_sqf_list_include",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**5 + 2*x**4*y + x**3*y**2")],
        {},
    ),
    (
        "IPolys.dmp_sqf_list_include",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**5 + 2*x**4*y + x**3*y**2")],
        {"all": True},
    ),
    (
        "IPolys.dup_gff_list",
        [RG("ZZ[x]"), X("ZZ[x]", "x**5 + 2*x**4 - x**3 - 2*x**2")],
        {},
    ),
    (
        "IPolys.dup_zz_mignotte_bound",
        [RG("ZZ[x]"), X("ZZ[x]", "x**3 + 14*x**2 + 56*x + 64")],
        {},
    ),
    ("IPolys.dup_zz_mignotte_bound", [RG("ZZ[x]"), X("ZZ[x]", "2*x**2 + 3*x + 4")], {}),
    (
        "IPolys.dup_zz_mignotte_bound",
        [
            RG("ZZ[x]"),
            X(
                "ZZ[x]",
                "87*x**7 + 4*x**6 + 80*x**5 + 17*x**4 + 9*x**3 + 12*x**2 + 49*x + 26",
            ),
        ],
        {},
    ),
    (
        "IPolys.dup_cyclotomic_p",
        [RG("ZZ[x]"), X("ZZ[x]", "x**16 + x**14 - x**10 + x**8 - x**6 + x**2 + 1")],
        {},
    ),
    (
        "IPolys.dup_cyclotomic_p",
        [RG("ZZ[x]"), X("ZZ[x]", "x**16 + x**14 - x**10 - x**8 - x**6 + x**2 + 1")],
        {},
    ),
    ("IPolys.dup_zz_factor", [RG("ZZ[x]"), X("ZZ[x]", "2*x**4 - 2")], {}),
    ("IPolys.dmp_zz_factor", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x**2 - 2*y**2")], {}),
    ("IPolys.dup_sturm", [RG("QQ[x]"), X("QQ[x]", "x**3 - 2*x**2 + x - 3")], {}),
    ("IPolys.dmp_LC", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x**2*y + x + 3")], {}),
    ("IPolys.dup_LC", [RG("ZZ[x]"), X("ZZ[x]", "3*x**2 + 1")], {}),
    ("IPolys.dmp_add_ground", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 1"), 4], {}),
    ("IPolys.dup_add_ground", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), 4], {}),
    ("IPolys.dmp_sub_ground", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 1"), 4], {}),
    ("IPolys.dup_sub_ground", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), 4], {}),
    ("IPolys.dmp_mul_ground", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + 1"), 4], {}),
    ("IPolys.dup_mul_ground", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1"), 4], {}),
    ("IPolys.dmp_quo_ground", [RG("QQ[x,y]"), X("QQ[x,y]", "x*y + 1"), 4], {}),
    ("IPolys.dup_quo_ground", [RG("ZZ[x]"), X("ZZ[x]", "4*x**2 + 2"), 2], {}),
    ("IPolys.dmp_exquo_ground", [RG("ZZ[x,y]"), X("ZZ[x,y]", "4*x*y + 2"), 2], {}),
    ("IPolys.dup_exquo_ground", [RG("ZZ[x]"), X("ZZ[x]", "4*x**2 + 3"), 2], {}),
    ("IPolys.dup_add_term", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), 2, 4], {}),
    ("IPolys.dup_sub_term", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), 2, 4], {}),
    ("IPolys.dup_mul_term", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 1"), 3, 2], {}),
    ("IPolys.dmp_clear_denoms", [RG("QQ[x,y]"), X("QQ[x,y]", "x/2 + y/3 + 1")], {}),
    ("IPolys.dup_clear_denoms", [RG("QQ[x]"), X("QQ[x]", "x/2 + 1/3")], {}),
    ("IPolys.dmp_degree", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y**2 + x**3")], {}),
    ("IPolys.dup_degree", [RG("ZZ[x]"), X("ZZ[x]", "x**3 + 1")], {}),
    ("IPolys.dmp_diff", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y + x*y**2"), 1], {}),
    ("IPolys.dmp_diff_in", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y + x*y**2"), 1, 1], {}),
    (
        "IPolys.dmp_diff_eval_in",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y + x*y**2"), 1, 2, 1],
        {},
    ),
    ("IPolys.dmp_eval_in", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y + x*y**2"), 2, 0], {}),
    ("IPolys.dmp_eval_tail", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y + x*y**2"), [2]], {}),
    (
        "IPolys.dmp_exquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x - y")],
        {},
    ),
    (
        "IPolys.dmp_exquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y**2"), X("ZZ[x,y]", "x - y")],
        {},
    ),
    ("IPolys.dmp_factor_list", [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x**2 - 2*y**2")], {}),
    (
        "IPolys.dmp_factor_list_include",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x**2 - 2*y**2")],
        {},
    ),
    ("IPolys.dup_factor_list", [RG("ZZ[x]"), X("ZZ[x]", "2*x**2 - 2")], {}),
    ("IPolys.dup_factor_list_include", [RG("ZZ[x]"), X("ZZ[x]", "2*x**2 - 2")], {}),
    (
        "IPolys.dmp_ff_lcm",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2 - y**2"), X("QQ[x,y]", "x - y")],
        {},
    ),
    (
        "IPolys.dup_ff_lcm",
        [RG("QQ[x]"), X("QQ[x]", "x**2 - 1"), X("QQ[x]", "2*x - 2")],
        {},
    ),
    (
        "IPolys.dmp_rr_lcm",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x - y")],
        {},
    ),
    (
        "IPolys.dmp_lcm",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x + y")],
        {},
    ),
    (
        "IPolys.dmp_ff_prs_gcd",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2 - y**2"), X("QQ[x,y]", "x - y")],
        {},
    ),
    (
        "IPolys.dmp_rr_prs_gcd",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x - y")],
        {},
    ),
    (
        "IPolys.dmp_gcd",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x*y - y**2")],
        {},
    ),
    (
        "IPolys.dmp_inner_gcd",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x*y - y**2")],
        {},
    ),
    (
        "IPolys.dmp_zz_heu_gcd",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x*y - y**2")],
        {},
    ),
    (
        "IPolys.dmp_qq_heu_gcd",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2/2 - y**2/2"), X("QQ[x,y]", "x*y - y**2")],
        {},
    ),
    (
        "IPolys.dup_qq_heu_gcd",
        [RG("QQ[x]"), X("QQ[x]", "x**2/2 - 1/2"), X("QQ[x]", "x - 1")],
        {},
    ),
    (
        "IPolys.dmp_ground_content",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    (
        "IPolys.dmp_ground_primitive",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "2*x*y + 6*x + 4*y + 12")],
        {},
    ),
    (
        "IPolys.dmp_ground_monic",
        [RG("QQ[x,y]"), X("QQ[x,y]", "3*x**2*y + 6*x + 9")],
        {},
    ),
    (
        "IPolys.dmp_ground_trunc",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "3*x**2*y + 8*x + 5"), 3],
        {},
    ),
    ("IPolys.dup_trunc", [RG("ZZ[x]"), X("ZZ[x]", "2*x**3 + 3*x**2 + 5*x + 7"), 3], {}),
    ("IPolys.dup_content", [RG("ZZ[x]"), X("ZZ[x]", "6*x**2 + 8*x + 12")], {}),
    ("IPolys.dup_primitive", [RG("ZZ[x]"), X("ZZ[x]", "6*x**2 + 8*x + 12")], {}),
    (
        "IPolys.dmp_inner_subresultants",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "x + y")],
        {},
    ),
    (
        "IPolys.dmp_subresultants",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "x + 2*y")],
        {},
    ),
    (
        "IPolys.dmp_prs_resultant",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y"), X("ZZ[x,y]", "x + 2*y")],
        {},
    ),
    (
        "IPolys.dmp_resultant",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y"), X("ZZ[x,y]", "x + 2*y")],
        {},
    ),
    (
        "IPolys.dmp_zz_collins_resultant",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y"), X("ZZ[x,y]", "x + 2*y")],
        {},
    ),
    (
        "IPolys.dmp_qq_collins_resultant",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**2/2 + y"), X("QQ[x,y]", "x + 2*y")],
        {},
    ),
    ("IPolys.dmp_irreducible_p", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + y**2")], {}),
    ("IPolys.dup_irreducible_p", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1")], {}),
    ("IPolys.dup_zz_irreducible_p", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 2")], {}),
    (
        "IPolys.dmp_pexquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 - y**2"), X("ZZ[x,y]", "x - y")],
        {},
    ),
    (
        "IPolys.dmp_pquo",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2 + x*y"), X("ZZ[x,y]", "2*x + 2*y")],
        {},
    ),
    ("IPolys.dmp_qq_i_factor", [RG("QQ_I[x,y]"), X("QQ_I[x,y]", "x**2 + y**2")], {}),
    ("IPolys.dup_qq_i_factor", [RG("QQ_I[x]"), X("QQ_I[x]", "x**2 + 4")], {}),
    ("IPolys.dmp_zz_i_factor", [RG("ZZ_I[x,y]"), X("ZZ_I[x,y]", "x**2 + y**2")], {}),
    ("IPolys.dup_zz_i_factor", [RG("ZZ_I[x]"), X("ZZ_I[x]", "x**2 + 4")], {}),
    ("IPolys.dmp_shift", [RG("ZZ[x,y]"), X("ZZ[x,y]", "x*y + x + 1"), [1, 2]], {}),
    ("IPolys.dup_shift", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 2*x + 1"), 2], {}),
    ("IPolys.dup_scale", [RG("ZZ[x]"), X("ZZ[x]", "x**2 - 2*x + 1"), 2], {}),
    (
        "IPolys.dmp_sqf_list",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**3 + 2*x**2*y + x*y**2")],
        {},
    ),
    (
        "IPolys.dmp_sqf_list_include",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**3 + 2*x**2*y + x*y**2")],
        {},
    ),
    (
        "IPolys.dup_sqf_list",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**5 + 16*x**4 + 50*x**3 + 76*x**2 + 56*x + 16")],
        {},
    ),
    (
        "IPolys.dup_sqf_list",
        [RG("ZZ[x]"), X("ZZ[x]", "2*x**5 + 16*x**4 + 50*x**3 + 76*x**2 + 56*x + 16")],
        {"all": True},
    ),
    ("IPolys.dup_sqf_list_include", [RG("ZZ[x]"), X("ZZ[x]", "2*x**3 + 2*x**2")], {}),
    (
        "IPolys.dmp_trial_division",
        [
            RG("ZZ[x,y]"),
            X("ZZ[x,y]", "x**2*y**2 - y**2"),
            [X("ZZ[x,y]", "x + 1"), X("ZZ[x,y]", "x - 1"), X("ZZ[x,y]", "y")],
        ],
        {},
    ),
    (
        "IPolys.dup_trial_division",
        [
            RG("ZZ[x]"),
            X("ZZ[x]", "x**3 - x**2 - x + 1"),
            [X("ZZ[x]", "x + 1"), X("ZZ[x]", "x - 1")],
        ],
        {},
    ),
    (
        "IPolys.dmp_zz_mignotte_bound",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**2*y + 3*x + 5")],
        {},
    ),
    ("IPolys.dup_zz_mignotte_bound", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 3*x + 5")], {}),
    ("IPolys.dmp_zz_wang_non_divisors", [RG("ZZ[x,y,z]"), [-1, 2, 3], 4, 5], {}),
    ("IPolys.dup_count_real_roots", [RG("QQ[x]"), X("QQ[x]", "x**3 - 2*x")], {}),
    (
        "IPolys.dup_count_real_roots",
        [RG("QQ[x]"), X("QQ[x]", "x**3 - 2*x")],
        {"inf": 0},
    ),
    ("IPolys.dup_count_complex_roots", [RG("ZZ[x]"), X("ZZ[x]", "x**4 + 1")], {}),
    ("IPolys.dup_cyclotomic_p", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + x + 1")], {}),
    (
        "IPolys.dup_cyclotomic_p",
        [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 2")],
        {"irreducible": True},
    ),
    (
        "IPolys.dup_euclidean_prs",
        [RG("QQ[x]"), X("QQ[x]", "x**4 - 2*x**2 + 1"), X("QQ[x]", "x**2 - 1")],
        {},
    ),
    (
        "IPolys.dup_primitive_prs",
        [RG("ZZ[x]"), X("ZZ[x]", "x**4 - 2*x**2 + 3"), X("ZZ[x]", "x**2 - 1")],
        {},
    ),
    (
        "IPolys.dup_gcdex",
        [
            RG("QQ[x]"),
            X("QQ[x]", "x**4 - 2*x**3 - 6*x**2 + 12*x + 15"),
            X("QQ[x]", "x**3 + x**2 - 4*x - 4"),
        ],
        {},
    ),
    (
        "IPolys.dup_half_gcdex",
        [
            RG("QQ[x]"),
            X("QQ[x]", "x**4 - 2*x**3 - 6*x**2 + 12*x + 15"),
            X("QQ[x]", "x**3 + x**2 - 4*x - 4"),
        ],
        {},
    ),
    ("IPolys.dup_invert", [RG("QQ[x]"), X("QQ[x]", "2*x"), X("QQ[x]", "x**2 - 5")], {}),
    (
        "IPolys.dup_isolate_real_roots",
        [RG("QQ[x]"), X("QQ[x]", "x**4 - 3*x**2 + 1")],
        {},
    ),
    (
        "IPolys.dup_isolate_real_roots",
        [RG("QQ[x]"), X("QQ[x]", "x**2 - 2")],
        {"eps": E("1/100")},
    ),
    ("IPolys.dup_isolate_real_roots_sqf", [RG("QQ[x]"), X("QQ[x]", "x**2 - 2")], {}),
    (
        "IPolys.dup_isolate_real_roots_list",
        [RG("QQ[x]"), [X("QQ[x]", "x**2 - 2"), X("QQ[x]", "x - 1")]],
        {},
    ),
    ("IPolys.dup_isolate_complex_roots_sqf", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 1")], {}),
    ("IPolys.dup_isolate_all_roots", [RG("ZZ[x]"), X("ZZ[x]", "x**3 - x")], {}),
    ("IPolys.dup_isolate_all_roots_sqf", [RG("ZZ[x]"), X("ZZ[x]", "x**3 + x")], {}),
    (
        "IPolys.dup_refine_real_root",
        [RG("QQ[x]"), X("QQ[x]", "x**2 - 2"), 1, 2],
        {"steps": 2},
    ),
    ("IPolys.dup_revert", [RG("QQ[x]"), X("QQ[x]", "x**2 + 1"), 4], {}),
    ("IPolys.dup_zz_cyclotomic_factor", [RG("ZZ[x]"), X("ZZ[x]", "x**6 - 1")], {}),
    ("IPolys.dup_zz_cyclotomic_factor", [RG("ZZ[x]"), X("ZZ[x]", "x**2 + 2")], {}),
    ("IPolys.dup_zz_cyclotomic_poly", [RG("ZZ[x]"), 6], {}),
    ("IPolys.dup_zz_factor_sqf", [RG("ZZ[x]"), X("ZZ[x]", "2*x**2 - 2")], {}),
    (
        "IPolys.dup_zz_hensel_lift",
        [
            RG("ZZ[x]"),
            5,
            X("ZZ[x]", "x**4 - 1"),
            [
                X("ZZ[x]", "x - 1"),
                X("ZZ[x]", "x - 2"),
                X("ZZ[x]", "x + 2"),
                X("ZZ[x]", "x + 1"),
            ],
            4,
        ],
        {},
    ),
    (
        "IPolys.dup_zz_hensel_step",
        [
            RG("ZZ[x]"),
            5,
            X("ZZ[x]", "x**4 - 1"),
            X("ZZ[x]", "x**3 + 2*x**2 - x - 2"),
            X("ZZ[x]", "x - 2"),
            X("ZZ[x]", "-1"),
            X("ZZ[x]", "2*x**2 - 2*x - 1"),
        ],
        {},
    ),
]
CASES += [
    (f"IPolys.fateman_poly_F_{number}", [RG(f"{domain}[{symbols}]")], {})
    for number in (1, 2, 3)
    for domain in ("ZZ", "QQ")
    for symbols in ("x", "x,y", "x,y,z")
]
CASES += [
    (
        "IPolys.dmp_trunc",
        [RG("ZZ[x,y]"), X("ZZ[x,y]", "x**3*y + 5*x + y**2"), X("ZZ[y]", "y + 1")],
        {},
    ),
    (
        "IPolys.dmp_trunc",
        [RG("QQ[x,y]"), X("QQ[x,y]", "x**3*y + 5*x + y**2"), X("QQ[y]", "0")],
        {},
    ),
]

# Large algebraic fields exercise adaptive modular gcd and both cofactors.
for degree in (8, 12):
    domain = f"QQ<2**(1/{degree})>[x]"
    alpha = f"2**(1/{degree})"
    h = f"(x**2 + ({alpha})*x + 1)"
    element_domain = DP(f"QQ<{alpha}>", "x")
    f = X(element_domain, f"3*{h}*(x**8 + ({alpha})*x + 3)")
    g = X(element_domain, f"5*{h}*(x**7 + (({alpha})+1)*x + 2)")
    for name in ("IPolys.dup_inner_gcd", "IPolys.dmp_inner_gcd"):
        CASES.append((name, [RG(domain), f, g], {}))
