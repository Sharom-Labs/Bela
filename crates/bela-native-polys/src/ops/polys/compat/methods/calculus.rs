use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DMP_DIFF,
    "dmp_diff",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("m", Ty::Any)]
);
ipoly!(
    IP_DMP_DIFF_EVAL_IN,
    "dmp_diff_eval_in",
    "p---",
    DropJ,
    [
        pos("f", Ty::Any),
        pos("m", Ty::Any),
        pos("a", Ty::Any),
        pos("j", Ty::Any)
    ]
);
ipoly!(
    IP_DMP_DIFF_IN,
    "dmp_diff_in",
    "p--",
    Poly,
    [pos("f", Ty::Any), pos("m", Ty::Any), pos("j", Ty::Any)]
);
ipoly!(
    IP_DMP_EVAL,
    "dmp_eval",
    "p-",
    Lower,
    [pos("f", Ty::Any), pos("a", Ty::Any)]
);
ipoly!(
    IP_DMP_EVAL_IN,
    "dmp_eval_in",
    "p--",
    DropJ,
    [pos("f", Ty::Any), pos("a", Ty::Any), pos("j", Ty::Any)]
);
ipoly!(
    IP_DMP_EVAL_TAIL,
    "dmp_eval_tail",
    "p-",
    Tail,
    [pos("f", Ty::Any), pos("A", Ty::Any)]
);
ipoly!(
    IP_DMP_INTEGRATE,
    "dmp_integrate",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("m", Ty::Any)]
);
ipoly!(
    IP_DMP_INTEGRATE_IN,
    "dmp_integrate_in",
    "p--",
    Poly,
    [pos("f", Ty::Any), pos("m", Ty::Any), pos("j", Ty::Any)]
);
ipoly!(
    IP_DUP_DIFF,
    "dup_diff",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("m", Ty::Any)]
);
ipoly!(
    IP_DUP_EVAL,
    "dup_eval",
    "p-",
    Raw,
    [pos("f", Ty::Any), pos("a", Ty::Any)]
);
ipoly!(
    IP_DUP_INTEGRATE,
    "dup_integrate",
    "p-",
    Poly,
    [pos("f", Ty::Any), pos("m", Ty::Any)]
);
