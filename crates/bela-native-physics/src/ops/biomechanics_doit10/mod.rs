//! Source characteristic-curve evaluation over live arguments and module helpers.
//! Formulae are the existing source formulae; no mathematical backend changes.
use crate::object::attr;
use crate::op::{Lit, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Func};
use bela_physics::biomechanics::Curve;

macro_rules! method {
    ($id:ident,$name:literal) => {
        pub static $id: Op = Op::method(
            concat!($name, ".doit"),
            concat!("sympy.physics.biomechanics.curve.", $name, ".doit"),
            $name,
            &[
                pos("self", Ty::Any),
                opt("deep", Ty::Any, Lit::Bool(true)),
                opt("evaluate", Ty::Any, Lit::Bool(true)),
                varkw("hints"),
            ],
            Ty::Any,
            doit,
        )
        .borrow_objects();
    };
}
method!(
    FIBERFORCELENGTHACTIVEDEGROOTE2016_DOIT,
    "FiberForceLengthActiveDeGroote2016"
);
method!(
    FIBERFORCELENGTHPASSIVEDEGROOTE2016_DOIT,
    "FiberForceLengthPassiveDeGroote2016"
);
method!(
    FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_DOIT,
    "FiberForceLengthPassiveInverseDeGroote2016"
);
method!(
    FIBERFORCEVELOCITYDEGROOTE2016_DOIT,
    "FiberForceVelocityDeGroote2016"
);
method!(
    FIBERFORCEVELOCITYINVERSEDEGROOTE2016_DOIT,
    "FiberForceVelocityInverseDeGroote2016"
);
method!(
    TENDONFORCELENGTHDEGROOTE2016_DOIT,
    "TendonForceLengthDeGroote2016"
);
method!(
    TENDONFORCELENGTHINVERSEDEGROOTE2016_DOIT,
    "TendonForceLengthInverseDeGroote2016"
);

const MODULE: &str = "sympy.physics.biomechanics.curve";
fn helper(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    c.host.module_operation(MODULE, name)
}
fn invoke(c: &Ctx<'_>, function: &Value, arg: Value) -> Result<Value> {
    if let Value::Builtin(name) = function {
        let e = c.sympify_expr(&arg)?;
        return Ok(Value::Expr(match *name {
            "UnevaluatedExpr" => c.core.unevaluated_expr(&e)?,
            "exp" => c.core.func(Func::Exp, &[e])?,
            "log" => c.core.func(Func::Log, &[e])?,
            "sqrt" => c.core.sqrt(&e)?,
            "sinh" => c.core.func(Func::Sinh, &[e])?,
            _ => return c.call_value(function, vec![arg]),
        }));
    }
    c.call_value(function, vec![arg])
}
fn add(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    crate::raw_ops::binary(c, crate::Arith::Add, &a, &b)
}
fn sub(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    crate::raw_ops::binary(c, crate::Arith::Sub, &a, &b)
}
fn mul(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    crate::raw_ops::binary(c, crate::Arith::Mul, &a, &b)
}
fn div(c: &Ctx<'_>, a: Value, b: Value) -> Result<Value> {
    super::concrete_finish4::quotient(c, &a, &b)
}
fn wrap(c: &Ctx<'_>, function: &Option<Value>, e: Value) -> Result<Value> {
    match function {
        Some(f) => invoke(c, f, e),
        None => Ok(e),
    }
}
fn unevaluated(c: &Ctx<'_>, evaluate: bool) -> Result<Option<Value>> {
    if evaluate {
        Ok(None)
    } else {
        helper(c, "UnevaluatedExpr").map(Some)
    }
}
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let curve = Curve::from_name(a.op.receiver.expect("curve receiver")).expect("known curve");
    let args = attr::get(c, &a.value(0), "args")?;
    let iterator = c.host.unpack_iterator(&args)?;
    let Some(first) = c.host.next_object(&iterator)? else {
        return Err(Error::InvalidArgument(
            "not enough values to unpack (expected at least 1, got 0)".into(),
        )
        .into());
    };
    // UNPACK_EX consumes the first item, then list(iterator): preserve its
    // second __iter__ and allocation-hint callbacks, not just its elements.
    let constants = c.host.list_value(&iterator)?;
    let mut values = vec![first];
    if let Some(items) = c.host.exact_unpack_items(&constants)? {
        values.extend(items);
    } else {
        let rest = c.host.iterator(&constants)?;
        while let Some(item) = c.host.next_object(&rest)? {
            values.push(item);
        }
    }
    if a.truthy(c, 1)? {
        let mut kwargs = vec![("deep".to_owned(), a.value(1))];
        kwargs.extend(a.varkw.clone());
        kwargs.push(("evaluate".to_owned(), a.value(2)));
        for value in &mut values {
            *value = c
                .host
                .call_method_preserving(value, "doit", vec![], kwargs.clone())?;
        }
    }
    let n = curve.nargs();
    if values.len() != n {
        return Err(Error::Unpack {
            expected: n - 1,
            got: values.len() - 1,
        }
        .into());
    }
    let evaluate = a.truthy(c, 2)?;
    let x = values[0].clone();
    let k = &values[1..];
    let one = || Value::int(1);
    match curve {
        Curve::TendonForceLength => {
            let exp = helper(c, "exp")?;
            let ue = unevaluated(c, evaluate)?;
            let delta = wrap(c, &ue, sub(c, x, k[1].clone())?)?;
            let term = invoke(c, &exp, mul(c, k[3].clone(), delta)?)?;
            sub(c, mul(c, k[0].clone(), term)?, k[2].clone())
        }
        Curve::TendonForceLengthInverse => {
            let log = helper(c, "log")?;
            let ue = unevaluated(c, evaluate)?;
            let ratio = wrap(c, &ue, div(c, add(c, x, k[2].clone())?, k[0].clone())?)?;
            add(
                c,
                div(c, invoke(c, &log, ratio)?, k[3].clone())?,
                k[1].clone(),
            )
        }
        Curve::FiberForceLengthPassive => {
            let exp = helper(c, "exp")?;
            let ue = unevaluated(c, evaluate)?;
            let delta = wrap(c, &ue, sub(c, x, one())?)?;
            let numerator = sub(
                c,
                invoke(c, &exp, div(c, mul(c, k[1].clone(), delta)?, k[0].clone())?)?,
                one(),
            )?;
            let exp = helper(c, "exp")?;
            let denominator = sub(c, invoke(c, &exp, k[1].clone())?, one())?;
            div(c, numerator, denominator)
        }
        Curve::FiberForceLengthPassiveInverse => {
            let log = helper(c, "log")?;
            let ue = unevaluated(c, evaluate)?;
            let exp = helper(c, "exp")?;
            let product = mul(c, x, sub(c, invoke(c, &exp, k[1].clone())?, one())?)?;
            let logarithm = invoke(c, &log, add(c, wrap(c, &ue, product)?, one())?)?;
            add(
                c,
                div(c, mul(c, k[0].clone(), logarithm)?, k[1].clone())?,
                one(),
            )
        }
        Curve::FiberForceLengthActive => {
            let mut total = None;
            for offset in [0, 4, 8] {
                let exp = helper(c, "exp")?;
                let ue = unevaluated(c, evaluate)?;
                let numerator = wrap(c, &ue, sub(c, x.clone(), k[offset + 1].clone())?)?;
                let denominator = add(
                    c,
                    k[offset + 2].clone(),
                    mul(c, k[offset + 3].clone(), x.clone())?,
                )?;
                let ratio = div(c, numerator, denominator)?;
                let square = crate::raw_ops::square(c, &ratio)?;
                let exponent = div(c, crate::raw_ops::negate(c, &square)?, Value::int(2))?;
                let term = mul(c, k[offset].clone(), invoke(c, &exp, exponent)?)?;
                total = Some(match total {
                    None => term,
                    Some(previous) => add(c, previous, term)?,
                });
            }
            Ok(total.expect("three terms"))
        }
        Curve::FiberForceVelocity => {
            let log = helper(c, "log")?;
            let linear = add(c, mul(c, k[1].clone(), x.clone())?, k[2].clone())?;
            let sqrt = helper(c, "sqrt")?;
            let ue = unevaluated(c, evaluate)?;
            let inner = wrap(c, &ue, add(c, mul(c, k[1].clone(), x)?, k[2].clone())?)?;
            let square = crate::raw_ops::square(c, &inner)?;
            let root = invoke(c, &sqrt, add(c, square, one())?)?;
            let logarithm = invoke(c, &log, add(c, linear, root)?)?;
            add(c, mul(c, k[0].clone(), logarithm)?, k[3].clone())
        }
        Curve::FiberForceVelocityInverse => {
            let sinh = helper(c, "sinh")?;
            let ue = unevaluated(c, evaluate)?;
            let delta = wrap(c, &ue, sub(c, x, k[3].clone())?)?;
            let sine = invoke(c, &sinh, div(c, delta, k[0].clone())?)?;
            div(c, sub(c, sine, k[2].clone())?, k[1].clone())
        }
    }
}
crate::register_ops! {
    FIBERFORCELENGTHACTIVEDEGROOTE2016_DOIT,
    FIBERFORCELENGTHPASSIVEDEGROOTE2016_DOIT,
    FIBERFORCELENGTHPASSIVEINVERSEDEGROOTE2016_DOIT,
    FIBERFORCEVELOCITYDEGROOTE2016_DOIT,
    FIBERFORCEVELOCITYINVERSEDEGROOTE2016_DOIT,
    TENDONFORCELENGTHDEGROOTE2016_DOIT,
    TENDONFORCELENGTHINVERSEDEGROOTE2016_DOIT,
}
