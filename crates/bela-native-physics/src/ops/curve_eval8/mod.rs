//! Shared-table operations of `sympy.physics.biomechanics.curve` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::value::Value;

/// `eval(cls, l_M_tilde, c0, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11)`
pub static FIBERFORCELENGTHACTIVEDEGROOTE2016_EVAL: Op = Op::method(
    "FiberForceLengthActiveDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.FiberForceLengthActiveDeGroote2016.eval",
    "FiberForceLengthActiveDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("l_M_tilde", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
        pos("c2", Ty::Any),
        pos("c3", Ty::Any),
        pos("c4", Ty::Any),
        pos("c5", Ty::Any),
        pos("c6", Ty::Any),
        pos("c7", Ty::Any),
        pos("c8", Ty::Any),
        pos("c9", Ty::Any),
        pos("c10", Ty::Any),
        pos("c11", Ty::Any),
    ],
    Ty::Any,
    fiberforcelengthactivedegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn fiberforcelengthactivedegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `eval(cls, l_M_tilde, c0, c1)`
pub static FIBERFORCELENGTHPASSIVEDEGROOTE2016_EVAL: Op = Op::method(
    "FiberForceLengthPassiveDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.FiberForceLengthPassiveDeGroote2016.eval",
    "FiberForceLengthPassiveDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("l_M_tilde", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
    ],
    Ty::Any,
    fiberforcelengthpassivedegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn fiberforcelengthpassivedegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `eval(cls, fl_M_pas, c0, c1)`
pub static FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_EVAL: Op = Op::method(
    "FiberForceLengthPassiveInverseDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.FiberForceLengthPassiveInverseDeGroote2016.eval",
    "FiberForceLengthPassiveInverseDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("fl_M_pas", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
    ],
    Ty::Any,
    fiberforcelengthpassiveinversedegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn fiberforcelengthpassiveinversedegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `eval(cls, v_M_tilde, c0, c1, c2, c3)`
pub static FIBERFORCEVELOCITYDEGROOTE2016_EVAL: Op = Op::method(
    "FiberForceVelocityDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.FiberForceVelocityDeGroote2016.eval",
    "FiberForceVelocityDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("v_M_tilde", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
        pos("c2", Ty::Any),
        pos("c3", Ty::Any),
    ],
    Ty::Any,
    fiberforcevelocitydegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn fiberforcevelocitydegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `eval(cls, fv_M, c0, c1, c2, c3)`
pub static FIBERFORCEVELOCITYINVERSEDEGROOTE2016_EVAL: Op = Op::method(
    "FiberForceVelocityInverseDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.FiberForceVelocityInverseDeGroote2016.eval",
    "FiberForceVelocityInverseDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("fv_M", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
        pos("c2", Ty::Any),
        pos("c3", Ty::Any),
    ],
    Ty::Any,
    fiberforcevelocityinversedegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn fiberforcevelocityinversedegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `eval(cls, l_T_tilde, c0, c1, c2, c3)`
pub static TENDONFORCELENGTHDEGROOTE2016_EVAL: Op = Op::method(
    "TendonForceLengthDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.TendonForceLengthDeGroote2016.eval",
    "TendonForceLengthDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("l_T_tilde", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
        pos("c2", Ty::Any),
        pos("c3", Ty::Any),
    ],
    Ty::Any,
    tendonforcelengthdegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn tendonforcelengthdegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

/// `eval(cls, fl_T, c0, c1, c2, c3)`
pub static TENDONFORCELENGTHINVERSEDEGROOTE2016_EVAL: Op = Op::method(
    "TendonForceLengthInverseDeGroote2016.eval",
    "sympy.physics.biomechanics.curve.TendonForceLengthInverseDeGroote2016.eval",
    "TendonForceLengthInverseDeGroote2016",
    &[
        pos("cls", Ty::Any),
        pos("fl_T", Ty::Any),
        pos("c0", Ty::Any),
        pos("c1", Ty::Any),
        pos("c2", Ty::Any),
        pos("c3", Ty::Any),
    ],
    Ty::Any,
    tendonforcelengthinversedegroote2016_eval,
)
.classmethod()
.borrow_objects();

fn tendonforcelengthinversedegroote2016_eval(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::None)
}

crate::register_ops! {
    FIBERFORCELENGTHACTIVEDEGROOTE2016_EVAL,
    FIBERFORCELENGTHPASSIVEDEGROOTE2016_EVAL,
    FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_EVAL,
    FIBERFORCEVELOCITYDEGROOTE2016_EVAL,
    FIBERFORCEVELOCITYINVERSEDEGROOTE2016_EVAL,
    TENDONFORCELENGTHDEGROOTE2016_EVAL,
    TENDONFORCELENGTHINVERSEDEGROOTE2016_EVAL,
}
