use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DUP_COUNT_COMPLEX_ROOTS,
    "dup_count_complex_roots",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("exclude", Ty::Any, Lit::None)
    ]
);
ipoly!(
    IP_DUP_COUNT_REAL_ROOTS,
    "dup_count_real_roots",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None)
    ]
);
ipoly!(
    IP_DUP_ISOLATE_ALL_ROOTS,
    "dup_isolate_all_roots",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_ISOLATE_REAL_ROOTS,
    "dup_isolate_real_roots",
    "p@",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("basis", Ty::Any, Lit::Bool(false)),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_ISOLATE_REAL_ROOTS_LIST,
    "dup_isolate_real_roots_list",
    "P@",
    Raw,
    [
        pos("polys", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("strict", Ty::Any, Lit::Bool(false)),
        opt("basis", Ty::Any, Lit::Bool(false)),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_REFINE_REAL_ROOT,
    "dup_refine_real_root",
    "p",
    Raw,
    [
        pos("f", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("disjoint", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);
ipoly!(
    IP_DUP_SIGN_VARIATIONS,
    "dup_sign_variations",
    "p",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(IP_DUP_STURM, "dup_sturm", "p", List, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_ROOT_LOWER_BOUND,
    "dup_root_lower_bound",
    "p@",
    Raw,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_ROOT_UPPER_BOUND,
    "dup_root_upper_bound",
    "p@",
    Raw,
    [pos("f", Ty::Any)]
);

ipoly!(
    IP_MOBIUS_STEP,
    "dup_step_refine_real_root",
    "p-",
    Raw,
    [
        pos("f", Ty::Any),
        pos("M", Ty::Any),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);

ipoly!(
    IP_MOBIUS_INNER,
    "dup_inner_refine_real_root",
    "p-",
    Raw,
    [
        pos("f", Ty::Any),
        pos("M", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("disjoint", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("mobius", Ty::Any, Lit::Bool(false))
    ]
);

ipoly!(
    IP_MOBIUS_OUTER,
    "dup_outer_refine_real_root",
    "p--",
    Raw,
    [
        pos("f", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("disjoint", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);

ipoly!(
    IP_MOBIUS_ISOLATE,
    "dup_inner_isolate_real_roots",
    "p",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false))
    ]
);

ipoly!(
    IP_MOBIUS_POSITIVE,
    "dup_inner_isolate_positive_roots",
    "p",
    Raw,
    [
        pos("f", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("mobius", Ty::Any, Lit::Bool(false))
    ]
);

ipoly!(
    IP_MOBIUS_NEGATIVE,
    "dup_inner_isolate_negative_roots",
    "p",
    Raw,
    [
        pos("f", Ty::Any),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("eps", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("mobius", Ty::Any, Lit::Bool(false))
    ]
);
