//! Existing polynomial snapshot formatting in the existing compatibility slot.
use crate::ops::tier1_poly_finish as mp;
use crate::runtime_object::Repr;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static MPF: Repr = Repr {
    class: mp::MPF,
    repr: |o| mp::mp_repr(o, true),
};
pub static MPC: Repr = Repr {
    class: mp::MPC,
    repr: |o| mp::mp_repr(o, true),
};
pub static DOMAIN_SCALAR: Repr = Repr {
    class: crate::ops::polys::domain_scalar::CLASS,
    repr: |o| o.attribute("element")?.py_repr(),
};
