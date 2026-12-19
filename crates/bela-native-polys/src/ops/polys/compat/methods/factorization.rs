use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DMP_EXT_FACTOR,
    "dmp_ext_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_FACTOR_LIST,
    "dmp_factor_list",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_FACTOR_LIST_INCLUDE,
    "dmp_factor_list_include",
    "p",
    Factors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_IRREDUCIBLE_P,
    "dmp_irreducible_p",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_QQ_I_FACTOR,
    "dmp_qq_i_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_TRIAL_DIVISION,
    "dmp_trial_division",
    "pP",
    Factors,
    [pos("f", Ty::Any), pos("factors", Ty::Any)]
);
ipoly!(
    IP_DMP_ZZ_DIOPHANTINE,
    "dmp_zz_diophantine",
    "Pp---",
    List,
    [
        pos("F", Ty::Any),
        pos("c", Ty::Any),
        pos("A", Ty::Any),
        pos("d", Ty::Any),
        pos("p", Ty::Any)
    ]
);
ipoly!(
    IP_DMP_ZZ_FACTOR,
    "dmp_zz_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_ZZ_I_FACTOR,
    "dmp_zz_i_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_ZZ_MIGNOTTE_BOUND,
    "dmp_zz_mignotte_bound",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_ZZ_WANG,
    "dmp_zz_wang",
    "p",
    List,
    [
        pos("f", Ty::Any),
        opt("mod", Ty::Any, Lit::None),
        opt("seed", Ty::Any, Lit::None)
    ]
);
ipoly!(
    IP_DMP_ZZ_WANG_HENSEL_LIFTING,
    "dmp_zz_wang_hensel_lifting",
    "pUM--",
    List,
    [
        pos("f", Ty::Any),
        pos("H", Ty::Any),
        pos("LC", Ty::Any),
        pos("A", Ty::Any),
        pos("p", Ty::Any)
    ]
);
ipoly!(
    IP_DMP_ZZ_WANG_LEAD_COEFFS,
    "dmp_zz_wang_lead_coeffs",
    "pT--U-",
    WangLC,
    [
        pos("f", Ty::Any),
        pos("T", Ty::Any),
        pos("cs", Ty::Any),
        pos("E", Ty::Any),
        pos("H", Ty::Any),
        pos("A", Ty::Any)
    ]
);
ipoly!(
    IP_DMP_ZZ_WANG_NON_DIVISORS,
    "dmp_zz_wang_non_divisors",
    "!---",
    Raw,
    [pos("E", Ty::Any), pos("cs", Ty::Any), pos("ct", Ty::Any)]
);
ipoly!(
    IP_DUP_CYCLOTOMIC_P,
    "dup_cyclotomic_p",
    "p",
    Raw,
    [
        pos("f", Ty::Any),
        opt("irreducible", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_EXT_FACTOR,
    "dup_ext_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_FACTOR_LIST,
    "dup_factor_list",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_FACTOR_LIST_INCLUDE,
    "dup_factor_list_include",
    "p",
    Factors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_GFF_LIST,
    "dup_gff_list",
    "p",
    Factors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_IRREDUCIBLE_P,
    "dup_irreducible_p",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_QQ_I_FACTOR,
    "dup_qq_i_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_GF_FACTOR,
    "dup_gf_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_TRIAL_DIVISION,
    "dup_trial_division",
    "pP",
    Factors,
    [pos("f", Ty::Any), pos("factors", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_CYCLOTOMIC_FACTOR,
    "dup_zz_cyclotomic_factor",
    "p",
    OptList,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_CYCLOTOMIC_POLY,
    "dup_zz_cyclotomic_poly",
    "-",
    Poly,
    [pos("n", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_FACTOR,
    "dup_zz_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_HENSEL_LIFT,
    "dup_zz_hensel_lift",
    "-pP-",
    List,
    [
        pos("p", Ty::Any),
        pos("f", Ty::Any),
        pos("f_list", Ty::Any),
        pos("l", Ty::Any)
    ]
);
ipoly!(
    IP_DUP_ZZ_HENSEL_STEP,
    "dup_zz_hensel_step",
    "-ppppp",
    Polys,
    [
        pos("m", Ty::Any),
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        pos("h", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any)
    ]
);
ipoly!(
    IP_DUP_ZZ_I_FACTOR,
    "dup_zz_i_factor",
    "p",
    CoeffFactors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_IRREDUCIBLE_P,
    "dup_zz_irreducible_p",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_MIGNOTTE_BOUND,
    "dup_zz_mignotte_bound",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DMP_GFF_LIST,
    "dmp_gff_list",
    "p",
    Factors,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_DIOPHANTINE,
    "dup_zz_diophantine",
    "P--",
    List,
    [pos("F", Ty::Any), pos("m", Ty::Any), pos("p", Ty::Any)]
);
ipoly!(
    IP_DUP_ZZ_ZASSENHAUS,
    "dup_zz_zassenhaus",
    "p",
    List,
    [pos("f", Ty::Any)]
);
