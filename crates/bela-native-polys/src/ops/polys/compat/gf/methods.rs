//! The `IPolys` methods over `GF(p)`: SymPy's signature, the call spec
//! and the result shape of each (see the module above).

use super::{GfOut, call};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::OnceLock;

const F: crate::op::Param = pos("f", Ty::Any);
const G: crate::op::Param = pos("g", Ty::Any);
const H: crate::op::Param = pos("h", Ty::Any);
const N: crate::op::Param = pos("n", Ty::Any);
const A: crate::op::Param = pos("a", Ty::Any);
const SYMMETRIC: crate::op::Param = opt("symmetric", Ty::Any, Lit::Bool(true));

gfpoly!(
    IP_TO_GF_DENSE,
    "to_gf_dense",
    "=",
    "g",
    Raw,
    [pos("element", Ty::Any)]
);
gfpoly!(
    IP_FROM_GF_DENSE,
    "from_gf_dense",
    "=",
    "a",
    Poly,
    [pos("element", Ty::Any)]
);
gfpoly!(IP_GF_RANDOM, "gf_random", "gf_random", "amd", Poly, [N]);
gfpoly!(
    IP_GF_IRREDUCIBLE,
    "gf_irreducible",
    "gf_irreducible",
    "amd",
    Poly,
    [N]
);
gfpoly!(IP_GF_DEGREE, "gf_degree", "*gf_degree", "g", Raw, [F]);
gfpoly!(IP_GF_LC, "gf_LC", "*gf_LC", "gd", Raw, [F]);
gfpoly!(IP_GF_TC, "gf_TC", "*gf_TC", "gd", Raw, [F]);
gfpoly!(IP_GF_STRIP, "gf_strip", "*gf_strip", "g", Poly, [F]);
gfpoly!(IP_GF_TRUNC, "gf_trunc", "*gf_strip", "gm", Poly, [F]);
gfpoly!(IP_GF_NORMAL, "gf_normal", "*gf_strip", "gmd", Poly, [F]);
gfpoly!(
    IP_GF_FROM_DICT,
    "gf_from_dict",
    "gf_from_dict",
    "amd",
    Poly,
    [F]
);
gfpoly!(
    IP_GF_TO_DICT,
    "gf_to_dict",
    "gf_to_dict",
    "gmk",
    Raw,
    [F, SYMMETRIC]
);
gfpoly!(
    IP_GF_FROM_INT_POLY,
    "gf_from_int_poly",
    "*gf_from_int_poly",
    "am",
    Poly,
    [F]
);
gfpoly!(
    IP_GF_TO_INT_POLY,
    "gf_to_int_poly",
    "*gf_to_int_poly",
    "gmk",
    Raw,
    [F, SYMMETRIC]
);
gfpoly!(IP_GF_NEG, "gf_neg", "gf_neg", "gmd", Poly, [F]);
gfpoly!(
    IP_GF_ADD_GROUND,
    "gf_add_ground",
    "gf_add_ground",
    "gamd",
    Poly,
    [F, A]
);
gfpoly!(
    IP_GF_SUB_GROUND,
    "gf_sub_ground",
    "gf_sub_ground",
    "gamd",
    Poly,
    [F, A]
);
gfpoly!(
    IP_GF_MUL_GROUND,
    "gf_mul_ground",
    "gf_mul_ground",
    "gamd",
    Poly,
    [F, A]
);
gfpoly!(
    IP_GF_QUO_GROUND,
    "gf_quo_ground",
    "gf_quo_ground",
    "gamd",
    Poly,
    [F, A]
);
gfpoly!(IP_GF_ADD, "gf_add", "gf_add", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_SUB, "gf_sub", "gf_sub", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_MUL, "gf_mul", "gf_mul", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_SQR, "gf_sqr", "gf_sqr", "gmd", Poly, [F]);
gfpoly!(
    IP_GF_ADD_MUL,
    "gf_add_mul",
    "gf_add_mul",
    "gggmd",
    Poly,
    [F, G, H]
);
gfpoly!(
    IP_GF_SUB_MUL,
    "gf_sub_mul",
    "gf_sub_mul",
    "gggmd",
    Poly,
    [F, G, H]
);
gfpoly!(IP_GF_DIV, "gf_div", "gf_div", "ggmd", Polys, [F, G]);
gfpoly!(IP_GF_REM, "gf_rem", "gf_rem", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_QUO, "gf_quo", "gf_quo", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_EXQUO, "gf_exquo", "gf_exquo", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_LSHIFT, "gf_lshift", "gf_lshift", "gad", Poly, [F, N]);
gfpoly!(IP_GF_RSHIFT, "gf_rshift", "gf_rshift", "gad", Poly, [F, N]);
gfpoly!(IP_GF_POW, "gf_pow", "gf_pow", "gamd", Poly, [F, N]);
gfpoly!(
    IP_GF_POW_MOD,
    "gf_pow_mod",
    "gf_pow_mod",
    "gagmd",
    Poly,
    [F, N, G]
);
gfpoly!(
    IP_GF_COFACTORS,
    "gf_cofactors",
    "gf_cofactors",
    "ggmd",
    Polys,
    [F, G]
);
gfpoly!(IP_GF_GCD, "gf_gcd", "gf_gcd", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_LCM, "gf_lcm", "gf_lcm", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_GCDEX, "gf_gcdex", "gf_gcdex", "ggmd", Poly, [F, G]);
gfpoly!(IP_GF_MONIC, "gf_monic", "gf_monic", "gmd", Poly, [F]);
gfpoly!(IP_GF_DIFF, "gf_diff", "gf_diff", "gmd", Poly, [F]);
gfpoly!(IP_GF_EVAL, "gf_eval", "gf_eval", "gamd", Raw, [F, A]);
gfpoly!(
    IP_GF_MULTI_EVAL,
    "gf_multi_eval",
    "gf_multi_eval",
    "gamd",
    Raw,
    [F, pos("A", Ty::Any)]
);
gfpoly!(
    IP_GF_COMPOSE,
    "gf_compose",
    "gf_compose",
    "ggmd",
    Poly,
    [F, G]
);
gfpoly!(
    IP_GF_COMPOSE_MOD,
    "gf_compose_mod",
    "gf_compose_mod",
    "gggmd",
    Poly,
    [G, H, F]
);
gfpoly!(
    IP_GF_TRACE_MAP,
    "gf_trace_map",
    "gf_trace_map",
    "gggagmd",
    Polys,
    [
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("c", Ty::Any),
        N,
        F
    ]
);
gfpoly!(
    IP_GF_IRRED_P_BEN_OR,
    "gf_irred_p_ben_or",
    "gf_irred_p_ben_or",
    "gmd",
    Raw,
    [F]
);
gfpoly!(
    IP_GF_IRRED_P_RABIN,
    "gf_irred_p_rabin",
    "gf_irred_p_rabin",
    "gmd",
    Raw,
    [F]
);
gfpoly!(
    IP_GF_IRREDUCIBLE_P,
    "gf_irreducible_p",
    "gf_irreducible_p",
    "gmd",
    Raw,
    [F]
);
gfpoly!(IP_GF_SQF_P, "gf_sqf_p", "gf_sqf_p", "gmd", Raw, [F]);
gfpoly!(
    IP_GF_SQF_PART,
    "gf_sqf_part",
    "gf_sqf_part",
    "gmd",
    Poly,
    [F]
);
// SymPy's body calls `gf_sqf_part` (and unpacks its result).
gfpoly!(
    IP_GF_SQF_LIST,
    "gf_sqf_list",
    "gf_sqf_part",
    "gmd",
    CoeffFactors,
    [F, opt("all", Ty::Any, Lit::Bool(false))]
);
gfpoly!(IP_GF_QMATRIX, "gf_Qmatrix", "gf_Qmatrix", "gmd", Raw, [F]);
gfpoly!(
    IP_GF_BERLEKAMP,
    "gf_berlekamp",
    "gf_berlekamp",
    "gmd",
    List,
    [F]
);
gfpoly!(
    IP_GF_DDF_ZASSENHAUS,
    "gf_ddf_zassenhaus",
    "gf_ddf_zassenhaus",
    "gmd",
    Factors,
    [F]
);
// SymPy's body drops `n`.
gfpoly!(
    IP_GF_EDF_ZASSENHAUS,
    "gf_edf_zassenhaus",
    "gf_edf_zassenhaus",
    "g_md",
    List,
    [F, N]
);
gfpoly!(
    IP_GF_DDF_SHOUP,
    "gf_ddf_shoup",
    "gf_ddf_shoup",
    "gmd",
    Factors,
    [F]
);
gfpoly!(
    IP_GF_EDF_SHOUP,
    "gf_edf_shoup",
    "gf_edf_shoup",
    "g_md",
    List,
    [F, N]
);
gfpoly!(
    IP_GF_ZASSENHAUS,
    "gf_zassenhaus",
    "gf_zassenhaus",
    "gmd",
    List,
    [F]
);
gfpoly!(IP_GF_SHOUP, "gf_shoup", "gf_shoup", "gmd", List, [F]);
gfpoly!(
    IP_GF_FACTOR_SQF,
    "gf_factor_sqf",
    "gf_factor_sqf",
    "gmdk",
    CoeffList,
    [F, opt("method", Ty::Any, Lit::None)]
);
gfpoly!(
    IP_GF_FACTOR,
    "gf_factor",
    "gf_factor",
    "gmd",
    CoeffFactors,
    [F]
);
