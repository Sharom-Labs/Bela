use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DMP_COMPOSE,
    "dmp_compose",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DMP_SHIFT,
    "dmp_shift",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("a", Ty::Any)]
);
ipoly!(
    IP_DUP_COMPOSE,
    "dup_compose",
    "pp",
    Poly,
    [pos("f", Ty::Any), pos("g", Ty::Any)]
);
ipoly!(
    IP_DUP_DECOMPOSE,
    "dup_decompose",
    "p",
    List,
    [pos("f", Ty::Any)]
);
ipoly!(
    IP_DUP_LSHIFT,
    "dup_lshift",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("n", Ty::Any)]
);
ipoly!(IP_DUP_MIRROR, "dup_mirror", "p", Poly, [pos("f", Ty::Any)]);
ipoly!(
    IP_DUP_REVERT,
    "dup_revert",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("n", Ty::Any)]
);
ipoly!(
    IP_DUP_RSHIFT,
    "dup_rshift",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("n", Ty::Any)]
);
ipoly!(
    IP_DUP_SCALE,
    "dup_scale",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("a", Ty::Any)]
);
ipoly!(
    IP_DUP_SHIFT,
    "dup_shift",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("a", Ty::Any)]
);
ipoly!(
    IP_DUP_TRANSFORM,
    "dup_transform",
    "ppp",
    Poly,
    [pos("f", Ty::Any), pos("p", Ty::Any), pos("q", Ty::Any)]
);
