//! Characteristic curve methods over canonical engine-owned function heads.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
use bela_physics::biomechanics::Curve;
#[allow(unused_imports)]
use bela_physics::prelude::*;

fn curve(a: &Args) -> Curve {
    Curve::from_name(a.op.receiver.expect("curve descriptor")).expect("native curve")
}
fn defaults(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let curve = curve(a);
    let function = ctx
        .host
        .function_reference(&a.value(0))?
        .ok_or_else(|| Error::Type("expected a function class".into()))?;
    let mut args = vec![ctx.sympify_expr(&a.value(1))?];
    args.extend(curve.defaults().iter().map(|text| decimal(ctx, text)));
    Ok(Value::Expr(function.apply(ctx.core, &args)?))
}
/// `Float(text)` of a decimal literal: at least 15 significant digits.
pub fn decimal(ctx: &Ctx<'_>, text: &str) -> bela_core::Expr {
    use bela_core::bela_mp::{Rnd, mpf};
    let digits = text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect::<String>();
    let precision = bela_core::dps_to_prec(digits.trim_start_matches('0').len().max(15) as i64);
    let value = mpf::from_str(text, precision, Rnd::Nearest).expect("native decimal constants");
    ctx.core.float_mpf(value, precision, false)
}
/// `curve.with_defaults(x)` on the native curve class.
pub fn with_defaults(ctx: &Ctx<'_>, curve: Curve, x: bela_core::Expr) -> Result<bela_core::Expr> {
    let function = crate::ops::n2_curve_functions::known(curve.name()).expect("native curve");
    let mut args = vec![x];
    args.extend(curve.defaults().iter().map(|text| decimal(ctx, text)));
    Ok(function.apply(ctx.core, &args)?)
}
fn fdiff(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let curve = curve(a);
    let expression = a.basic(ctx, 0)?;
    let argument = a.value(1);
    if expression.args().len() == curve.nargs() {
        for index in 1..=curve.nargs() {
            if ctx.host.eq(&argument, &Value::int(index as i64))?
                && let Some(result) =
                    ctx.core
                        .biomechanics_curve_fdiff(curve, expression.args(), index)
            {
                return Ok(Value::Expr(result));
            }
        }
    }
    Err(Error::InvalidArgument(format!(
        "{}{} for Function {expression}",
        bela_core::ARGUMENT_INDEX_ERROR,
        ctx.host.to_str(&argument)?
    ))
    .into())
}
// Descriptors below use the exact public SymPy signatures.
pub static FIBERFORCELENGTHACTIVEDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "FiberForceLengthActiveDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.FiberForceLengthActiveDeGroote2016.with_defaults",
    "FiberForceLengthActiveDeGroote2016",
    &[pos("cls", Ty::Any), pos("l_M_tilde", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static FIBERFORCELENGTHACTIVEDEGROOTE2016_FDIFF: Op = Op::method(
    "FiberForceLengthActiveDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.FiberForceLengthActiveDeGroote2016.fdiff",
    "FiberForceLengthActiveDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);
pub static FIBERFORCELENGTHPASSIVEDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "FiberForceLengthPassiveDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.FiberForceLengthPassiveDeGroote2016.with_defaults",
    "FiberForceLengthPassiveDeGroote2016",
    &[pos("cls", Ty::Any), pos("l_M_tilde", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static FIBERFORCELENGTHPASSIVEDEGROOTE2016_FDIFF: Op = Op::method(
    "FiberForceLengthPassiveDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.FiberForceLengthPassiveDeGroote2016.fdiff",
    "FiberForceLengthPassiveDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);
pub static FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "FiberForceLengthPassiveInverseDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.FiberForceLengthPassiveInverseDeGroote2016.with_defaults",
    "FiberForceLengthPassiveInverseDeGroote2016",
    &[pos("cls", Ty::Any), pos("fl_M_pas", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_FDIFF: Op = Op::method(
    "FiberForceLengthPassiveInverseDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.FiberForceLengthPassiveInverseDeGroote2016.fdiff",
    "FiberForceLengthPassiveInverseDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);
pub static FIBERFORCEVELOCITYDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "FiberForceVelocityDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.FiberForceVelocityDeGroote2016.with_defaults",
    "FiberForceVelocityDeGroote2016",
    &[pos("cls", Ty::Any), pos("v_M_tilde", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static FIBERFORCEVELOCITYDEGROOTE2016_FDIFF: Op = Op::method(
    "FiberForceVelocityDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.FiberForceVelocityDeGroote2016.fdiff",
    "FiberForceVelocityDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);
pub static FIBERFORCEVELOCITYINVERSEDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "FiberForceVelocityInverseDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.FiberForceVelocityInverseDeGroote2016.with_defaults",
    "FiberForceVelocityInverseDeGroote2016",
    &[pos("cls", Ty::Any), pos("fv_M", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static FIBERFORCEVELOCITYINVERSEDEGROOTE2016_FDIFF: Op = Op::method(
    "FiberForceVelocityInverseDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.FiberForceVelocityInverseDeGroote2016.fdiff",
    "FiberForceVelocityInverseDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);
pub static TENDONFORCELENGTHDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "TendonForceLengthDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.TendonForceLengthDeGroote2016.with_defaults",
    "TendonForceLengthDeGroote2016",
    &[pos("cls", Ty::Any), pos("l_T_tilde", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static TENDONFORCELENGTHDEGROOTE2016_FDIFF: Op = Op::method(
    "TendonForceLengthDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.TendonForceLengthDeGroote2016.fdiff",
    "TendonForceLengthDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);
pub static TENDONFORCELENGTHINVERSEDEGROOTE2016_WITH_DEFAULTS: Op = Op::method(
    "TendonForceLengthInverseDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.curve.TendonForceLengthInverseDeGroote2016.with_defaults",
    "TendonForceLengthInverseDeGroote2016",
    &[pos("cls", Ty::Any), pos("fl_T", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod();
pub static TENDONFORCELENGTHINVERSEDEGROOTE2016_FDIFF: Op = Op::method(
    "TendonForceLengthInverseDeGroote2016.fdiff",
    "sympy.physics.biomechanics.curve.TendonForceLengthInverseDeGroote2016.fdiff",
    "TendonForceLengthInverseDeGroote2016",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fdiff,
);

// Inverse methods deliberately do not inspect self or argindex. Module
// lookup is runtime class data, never a callback for default mathematics.
macro_rules! inverse {
    ($id:ident, $name:literal, $target:literal) => {
        pub static $id: Op = Op::method(
            concat!($name, ".inverse"),
            concat!("sympy.physics.biomechanics.curve.", $name, ".inverse"),
            $name,
            &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
            Ty::Any,
            |c, _| {
                c.host.module_value(
                    "sympy.physics.biomechanics.curve",
                    $target,
                    Value::Function(
                        crate::function_classes::known($target).expect("canonical curve class"),
                    ),
                )
            },
        )
        .borrow_objects();
    };
}
inverse!(
    TENDONFORCELENGTHDEGROOTE2016_INVERSE,
    "TendonForceLengthDeGroote2016",
    "TendonForceLengthInverseDeGroote2016"
);
inverse!(
    TENDONFORCELENGTHINVERSEDEGROOTE2016_INVERSE,
    "TendonForceLengthInverseDeGroote2016",
    "TendonForceLengthDeGroote2016"
);
inverse!(
    FIBERFORCELENGTHPASSIVEDEGROOTE2016_INVERSE,
    "FiberForceLengthPassiveDeGroote2016",
    "FiberForceLengthPassiveInverseDeGroote2016"
);
inverse!(
    FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_INVERSE,
    "FiberForceLengthPassiveInverseDeGroote2016",
    "FiberForceLengthPassiveDeGroote2016"
);
inverse!(
    FIBERFORCEVELOCITYDEGROOTE2016_INVERSE,
    "FiberForceVelocityDeGroote2016",
    "FiberForceVelocityInverseDeGroote2016"
);
inverse!(
    FIBERFORCEVELOCITYINVERSEDEGROOTE2016_INVERSE,
    "FiberForceVelocityInverseDeGroote2016",
    "FiberForceVelocityDeGroote2016"
);
