use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DMP_CANCEL,
    "dmp_cancel",
    "pp",
    Cancel,
    [
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("include", Ty::Any, Lit::Bool(true))
    ]
);
ipoly!(
    IP_DMP_CONTENT,
    "dmp_content",
    "p",
    Lower,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_DISCRIMINANT,
    "dmp_discriminant",
    "p",
    Lower,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_FF_LCM,
    "dmp_ff_lcm",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_FF_PRS_GCD,
    "dmp_ff_prs_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_GCD,
    "dmp_gcd",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_CONTENT,
    "dmp_ground_content",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_EXTRACT,
    "dmp_ground_extract",
    "pp",
    RawPolys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_GROUND_PRIMITIVE,
    "dmp_ground_primitive",
    "p",
    RawPolys,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_INNER_GCD,
    "dmp_inner_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_INNER_SUBRESULTANTS,
    "dmp_inner_subresultants",
    "pp",
    ListRaw,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_LCM,
    "dmp_lcm",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_PRIMITIVE,
    "dmp_primitive",
    "p",
    LowerPolys,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_PRS_RESULTANT,
    "dmp_prs_resultant",
    "pp",
    LowerList,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_QQ_COLLINS_RESULTANT,
    "dmp_qq_collins_resultant",
    "pp",
    Lower,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_QQ_HEU_GCD,
    "dmp_qq_heu_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_RESULTANT,
    "dmp_resultant",
    "pp",
    Lower,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_RR_LCM,
    "dmp_rr_lcm",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_RR_PRS_GCD,
    "dmp_rr_prs_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_SUBRESULTANTS,
    "dmp_subresultants",
    "pp",
    List,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_ZZ_COLLINS_RESULTANT,
    "dmp_zz_collins_resultant",
    "pp",
    Lower,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_ZZ_HEU_GCD,
    "dmp_zz_heu_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_CANCEL,
    "dup_cancel",
    "pp",
    Cancel,
    [
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("include", Ty::Any, Lit::Bool(true))
    ]
);
ipoly!(IP_DUP_CONTENT, "dup_content", "p", Raw, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_DISCRIMINANT,
    "dup_discriminant",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_EUCLIDEAN_PRS,
    "dup_euclidean_prs",
    "pp",
    List,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_EXTRACT,
    "dup_extract",
    "pp",
    RawPolys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_FF_LCM,
    "dup_ff_lcm",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_FF_PRS_GCD,
    "dup_ff_prs_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_GCD,
    "dup_gcd",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_GCDEX,
    "dup_gcdex",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_HALF_GCDEX,
    "dup_half_gcdex",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_INNER_GCD,
    "dup_inner_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_INNER_SUBRESULTANTS,
    "dup_inner_subresultants",
    "pp",
    ListRaw,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_LCM,
    "dup_lcm",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_PRIMITIVE,
    "dup_primitive",
    "p",
    RawPolys,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_PRIMITIVE_PRS,
    "dup_primitive_prs",
    "pp",
    List,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_PRS_RESULTANT,
    "dup_prs_resultant",
    "pp",
    LowerList,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_QQ_HEU_GCD,
    "dup_qq_heu_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_RESULTANT,
    "dup_resultant",
    "pp",
    Raw,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_RR_LCM,
    "dup_rr_lcm",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_RR_PRS_GCD,
    "dup_rr_prs_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_SUBRESULTANTS,
    "dup_subresultants",
    "pp",
    List,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_HEU_GCD,
    "dup_zz_heu_gcd",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_EUCLIDEAN_PRS,
    "dmp_euclidean_prs",
    "pp",
    List,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_GCDEX,
    "dmp_gcdex",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_HALF_GCDEX,
    "dmp_half_gcdex",
    "pp",
    Polys,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_PRIMITIVE_PRS,
    "dmp_primitive_prs",
    "pp",
    List,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);

ipoly!(
    IP_DMP_ZZ_MODULAR_RESULTANT,
    "dmp_zz_modular_resultant",
    "pp-",
    Lower,
    [pos("f", Ty::Any), pos("g", Ty::Any), pos("p", Ty::Any)]
);
