use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DMP_SQF_LIST,
    "dmp_sqf_list",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))]
);
ipoly!(
    IP_DMP_SQF_LIST_INCLUDE,
    "dmp_sqf_list_include",
    "p",
    Factors,
    [pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))]
);
ipoly!(
    IP_DMP_SQF_NORM,
    "dmp_sqf_norm",
    "p",
    NormPolys,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DMP_SQF_P, "dmp_sqf_p", "p", Raw, [pos("f", Ty::Any)]);
ipoly!(
    IP_DMP_SQF_PART,
    "dmp_sqf_part",
    "p",
    Poly,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ISOLATE_ALL_ROOTS_SQF,
    "dup_isolate_all_roots_sqf",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("blackbox", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_ISOLATE_COMPLEX_ROOTS_SQF,
    "dup_isolate_complex_roots_sqf",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("blackbox", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_ISOLATE_REAL_ROOTS_SQF,
    "dup_isolate_real_roots_sqf",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("blackbox", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_GF_SQF_PART,
    "dup_gf_sqf_part",
    "p",
    Poly,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_GF_SQF_LIST,
    "dup_gf_sqf_list",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))]
);
ipoly!(
    IP_DUP_SQF_LIST,
    "dup_sqf_list",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))]
);
ipoly!(
    IP_DUP_SQF_LIST_INCLUDE,
    "dup_sqf_list_include",
    "p",
    Factors,
    [pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))]
);
ipoly!(
    IP_DUP_SQF_NORM,
    "dup_sqf_norm",
    "p",
    NormPolys,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DUP_SQF_P, "dup_sqf_p", "p", Raw, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_SQF_PART,
    "dup_sqf_part",
    "p",
    Poly,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_FACTOR_SQF,
    "dup_zz_factor_sqf",
    "p",
    CoeffList,
    [pos("f", Ty::Any)]
);
