//! Source dense-fraction substitution over live coefficient sequences.
use crate::object::{attr, base, class, instance, iter};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::{Error, EvalfDictOptions, EvalfQuad};
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
use bela_polys::domain::{Coef, Dom};

const MODULE: &str = "sympy.holonomic.holonomic";

static MP_CONTEXT: class::ClassSpec = class::ClassSpec {
    key: "mpmath.ctx_mp.MPContext",
    name: "MPContext",
    module: "mpmath.ctx_mp",
    properties: &[],
    methods: &[],
};
static SINGLETON_REGISTRY: class::ClassSpec = class::ClassSpec {
    key: "sympy.core.singleton.SingletonRegistry",
    name: "SingletonRegistry",
    module: "sympy.core.singleton",
    properties: &[],
    methods: &[],
};
crate::register_classes! { MP_CONTEXT, SINGLETON_REGISTRY }

/// PRIVATE_FUNCTIONS: native singleton namespace, not a sentinel overloaded
/// with Python None. A caller's replaced S (including None) retains lookup.
fn native_singletons() -> Value {
    static REGISTRY: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    REGISTRY
        .get_or_init(|| {
            let value = Value::Shared(
                instance::new(&SINGLETON_REGISTRY, SINGLETON_REGISTRY.identity()).object(),
            );
            let c = crate::protocols::native_ctx();
            attr::set(&c, &value, "Zero", Value::Expr(c.core.zero()))
                .expect("fresh native singleton namespace");
            value
        })
        .clone()
}

/// PRIVATE_FUNCTIONS: the native mpmath module's actual mutable context
/// singleton. Hosted modules supply their own context through module lookup;
/// this is independent engine state, never a snapshot of a caller's context.
pub(crate) fn native_mp() -> Value {
    static CONTEXT: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    CONTEXT
        .get_or_init(|| {
            let value = Value::Shared(instance::new(&MP_CONTEXT, MP_CONTEXT.identity()).object());
            attr::set(
                &crate::protocols::native_ctx(),
                &value,
                "prec",
                Value::int(53),
            )
            .expect("fresh native MPContext dictionary");
            value
        })
        .clone()
}
pub static DMFSUBS: Op = Op::function(
    "DMFsubs",
    "sympy.holonomic.holonomic.DMFsubs",
    &[
        pos("frac", Ty::Any),
        pos("x0", Ty::Any),
        opt("mpm", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    dmfsubs,
)
.borrow_objects();

fn dmfsubs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fraction = a.value(0);
    let dmf = c.host.module_value(
        MODULE,
        "DMF",
        Value::ClassIdentity(
            class::spec("sympy.polys.polyclasses.DMF")
                .expect("DMF class")
                .identity(),
        ),
    )?;
    if !c.host.instance_of(&fraction, &dmf)? {
        return Ok(fraction);
    }
    let p = attr::get(c, &fraction, "num")?;
    let q = attr::get(c, &fraction, "den")?;
    let zero = || -> Result<Value> {
        let singleton = c.host.module_value(MODULE, "S", native_singletons())?;
        attr::get(c, &singleton, "Zero")
    };
    let mut numerator = zero()?;
    let mut denominator = zero()?;
    let mpm = a.value(2);
    let mp = if c.host.truthy(&mpm)? {
        Some(c.host.module_value("mpmath", "mp", native_mp())?)
    } else {
        None
    };
    evaluate(c, &p, &a.value(1), &mpm, mp.as_ref(), &mut numerator)?;
    evaluate(c, &q, &a.value(1), &mpm, mp.as_ref(), &mut denominator)?;
    for value in [&mut numerator, &mut denominator] {
        let poly =
            c.host
                .module_value(MODULE, "PolyElement", Value::Class("PolyElement".into()))?;
        let frac =
            c.host
                .module_value(MODULE, "FracElement", Value::Class("FracElement".into()))?;
        let polynomial = c.host.instance_of(value, &poly)? || c.host.instance_of(value, &frac)?;
        if polynomial {
            *value = attr::call(c, value, "as_expr", vec![])?;
        }
    }
    crate::raw_ops::true_divide(c, &numerator, &denominator)
}

/// PRIVATE_FUNCTIONS: source reversed iteration stays live across arithmetic
/// and truth/precision callbacks; never precollect a caller's sequence.
fn evaluate(
    c: &Ctx<'_>,
    coefficients: &Value,
    point: &Value,
    mpm: &Value,
    mp: Option<&Value>,
    result: &mut Value,
) -> Result<()> {
    let iterator = iter::reversed(c, coefficients)?;
    let mut exponent = 0usize;
    loop {
        let next = match &iterator {
            Value::Iter(next) => (next
                .lock()
                .map_err(|_| Error::Type("iterator lock poisoned".into()))?)(
            )?,
            _ => c.host.next_object(&iterator)?,
        };
        let Some(mut coefficient) = next else { break };
        if c.host.truthy(mpm)? {
            coefficient = mpmath_coefficient(c, &coefficient, mp)?;
        }
        let power = crate::raw_ops::natural_power(c, point, exponent)?;
        let term = crate::raw_ops::binary(c, Arith::Mul, &coefficient, &power)?;
        *result = if let Some(value) = c.host.inplace_operator("+", result, &term)? {
            value
        } else {
            crate::raw_ops::binary(c, Arith::Add, result, &term)?
        };
        exponent += 1;
    }
    Ok(())
}

static SYMPIFY: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("sympy.core.sympify.sympify");

/// PRIVATE_FUNCTIONS: actual sympify/_to_mpmath calls for runtime operands.
/// Native numbers use the existing MPF/MPC mathematical representation and
/// evalf engine, not a new profile, expression-zero coefficient, or Python body.
pub(crate) fn mpmath_coefficient(
    c: &Ctx<'_>,
    coefficient: &Value,
    mp: Option<&Value>,
) -> Result<Value> {
    let value = base::call_helper(
        c,
        MODULE,
        "sympify",
        vec![coefficient.clone()],
        |c, args| c.host.call_operation(c, &SYMPIFY, args),
    )?;
    let precision = || -> Result<Value> {
        let mp = mp.ok_or_else(|| {
            Error::UnboundLocal(
                "cannot access local variable 'mp' where it is not associated with a value".into(),
            )
        })?;
        attr::get(c, mp, "prec")
    };
    if c.host.exports_containers()
        || !matches!(value, Value::Expr(_))
        || !c.host.instance_of(&value, &Value::Class("Expr".into()))?
    {
        return attr::call_lazy(c, &value, "_to_mpmath", || Ok(vec![precision()?]));
    }
    let precision = precision()?;
    let expression = c.sympify_expr(&value)?;
    if let Some(bela_core::Number::Integer(value)) = expression.as_number() {
        return Ok(Value::Int(value.clone()));
    }
    let bits = c.index(&precision, "prec")?;
    if let Some(value) = c.core.as_mpf_val(&expression, bits) {
        return Ok(Value::element(
            &Dom::RR(bits),
            Coef::Real(Box::new(value), bits),
        ));
    }
    match c
        .core
        .evalf_parts(&expression, bits, &EvalfDictOptions::default())
    {
        Ok(EvalfQuad::Parts(parts)) => {
            let re = parts.re.unwrap_or_else(bela_mp::mpf::Mpf::zero);
            if let Some(im) = parts.im {
                Ok(Value::element(
                    &Dom::CC(bits),
                    Coef::Cplx(Box::new((re, im)), bits),
                ))
            } else {
                Ok(Value::element(
                    &Dom::RR(bits),
                    Coef::Real(Box::new(re), bits),
                ))
            }
        }
        Ok(EvalfQuad::Zoo) => {
            Err(Error::InvalidArgument("cannot convert to mpmath number".into()).into())
        }
        Err(bela_core::EvalfError::NotImplemented(_)) => {
            let failure = || Error::InvalidArgument("cannot convert to mpmath number".into());
            let value = c
                .core
                .eval_evalf_at(&expression, bits)
                .ok_or_else(failure)?;
            if let Some(bela_core::Number::Float(value)) = value.as_number() {
                return Ok(Value::element(
                    &Dom::RR(bits),
                    Coef::Real(Box::new(value.mpf().clone()), bits),
                ));
            }
            let (re, im) = c.core.as_real_imag_pub(&value)?;
            let part = |expression: &bela_core::Expr| -> Result<bela_mp::mpf::Mpf> {
                match expression.as_number() {
                    Some(bela_core::Number::Integer(value)) => Ok(bela_mp::mpf::from_int(
                        value.to_big(),
                        0,
                        bela_mp::mpf::Rnd::Nearest,
                    )),
                    Some(bela_core::Number::Float(value)) => Ok(value.mpf().clone()),
                    _ => Err(failure().into()),
                }
            };
            Ok(Value::element(
                &Dom::CC(bits),
                Coef::Cplx(Box::new((part(&re)?, part(&im)?)), bits),
            ))
        }
        Err(error) => Err(crate::error::evalf_error(error)),
    }
}

crate::register_ops! { DMFSUBS }
