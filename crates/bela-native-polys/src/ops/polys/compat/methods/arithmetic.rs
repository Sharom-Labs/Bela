use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(IP_DMP_ABS, "dmp_abs", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_ADD,
    "dmp_add",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_ADD_GROUND,
    "dmp_add_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DMP_ADD_MUL,
    "dmp_add_mul",
    "ppp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any), pos("h", Ty::Any)]
);
ipoly!(
    IP_DMP_ADD_TERM,
    "dmp_add_term",
    "pt-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any), pos("i", Ty::Any)]
);
ipoly!(
    IP_DMP_DIV,
    "dmp_div",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_EXPAND,
    "dmp_expand",
    "P",
    Poly,
    [pos("polys", Ty::Any)]
);
ipoly!(
    IP_DMP_EXQUO,
    "dmp_exquo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_EXQUO_GROUND,
    "dmp_exquo_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DMP_FF_DIV,
    "dmp_ff_div",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_MONIC,
    "dmp_ground_monic",
    "p",
    Poly,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_TRUNC,
    "dmp_ground_trunc",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("p", Ty::Any)]
);
ipoly!(
    IP_DMP_MUL,
    "dmp_mul",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_MUL_GROUND,
    "dmp_mul_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DMP_MUL_TERM,
    "dmp_mul_term",
    "pt-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any), pos("i", Ty::Any)]
);
ipoly!(IP_DMP_NEG, "dmp_neg", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_PDIV,
    "dmp_pdiv",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_PEXQUO,
    "dmp_pexquo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_POW,
    "dmp_pow",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("n", Ty::Any)]
);
ipoly!(
    IP_DMP_PQUO,
    "dmp_pquo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_PREM,
    "dmp_prem",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_QUO,
    "dmp_quo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_QUO_GROUND,
    "dmp_quo_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DMP_REM,
    "dmp_rem",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_RR_DIV,
    "dmp_rr_div",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(IP_DMP_SQR, "dmp_sqr", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_SUB,
    "dmp_sub",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_SUB_GROUND,
    "dmp_sub_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DMP_SUB_MUL,
    "dmp_sub_mul",
    "ppp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any), pos("h", Ty::Any)]
);
ipoly!(
    IP_DMP_SUB_TERM,
    "dmp_sub_term",
    "pt-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any), pos("i", Ty::Any)]
);
ipoly!(IP_DUP_ABS, "dup_abs", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_ADD,
    "dup_add",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_ADD_GROUND,
    "dup_add_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DUP_ADD_MUL,
    "dup_add_mul",
    "ppp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any), pos("h", Ty::Any)]
);
ipoly!(
    IP_DUP_ADD_TERM,
    "dup_add_term",
    "p--",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any), pos("i", Ty::Any)]
);
ipoly!(
    IP_DUP_DIV,
    "dup_div",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_EXPAND,
    "dup_expand",
    "P",
    Poly,
    [pos("polys", Ty::Any)]
);
ipoly!(
    IP_DUP_EXQUO,
    "dup_exquo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_EXQUO_GROUND,
    "dup_exquo_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DUP_FF_DIV,
    "dup_ff_div",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_INVERT,
    "dup_invert",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(IP_DUP_MONIC, "dup_monic", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_MUL,
    "dup_mul",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_MUL_GROUND,
    "dup_mul_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DUP_MUL_TERM,
    "dup_mul_term",
    "p--",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any), pos("i", Ty::Any)]
);
ipoly!(IP_DUP_NEG, "dup_neg", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_PDIV,
    "dup_pdiv",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_PEXQUO,
    "dup_pexquo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_POW,
    "dup_pow",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("n", Ty::Any)]
);
ipoly!(
    IP_DUP_PQUO,
    "dup_pquo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_PREM,
    "dup_prem",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_QUO,
    "dup_quo",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_QUO_GROUND,
    "dup_quo_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DUP_REM,
    "dup_rem",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_RR_DIV,
    "dup_rr_div",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(IP_DUP_SQR, "dup_sqr", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_SUB,
    "dup_sub",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_SUB_GROUND,
    "dup_sub_ground",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any)]
);
ipoly!(
    IP_DUP_SUB_MUL,
    "dup_sub_mul",
    "ppp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any), pos("h", Ty::Any)]
);
ipoly!(
    IP_DUP_SUB_TERM,
    "dup_sub_term",
    "p--",
    Poly,
    [pos("f", Ty::Any), pos("c", Ty::Any), pos("i", Ty::Any)]
);
ipoly!(
    IP_DUP_TRUNC,
    "dup_trunc",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("p", Ty::Any)]
);
ipoly!(
    IP_DMP_INVERT,
    "dmp_invert",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);

ipoly!(
    IP_DMP_TRUNC,
    "dmp_trunc",
    "pt",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
