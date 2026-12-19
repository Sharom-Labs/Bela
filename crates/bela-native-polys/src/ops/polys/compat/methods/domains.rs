use super::*;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

ipoly!(
    IP_DMP_CLEAR_DENOMS,
    "dmp_clear_denoms",
    "p",
    RawPolys,
    [pos("f", Ty::Any), opt("convert", Ty::Any, Lit::Bool(false))]
);
ipoly!(
    IP_DUP_CLEAR_DENOMS,
    "dup_clear_denoms",
    "p",
    RawPolys,
    [pos("f", Ty::Any), opt("convert", Ty::Any, Lit::Bool(false))]
);
