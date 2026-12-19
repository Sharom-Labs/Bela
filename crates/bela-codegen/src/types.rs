//! The methods of the `Type` classes: `Type.from_expr`, `cast_check`,
//! `cast_nocheck`, the integer types' `min`/`max` and the float types'
//! limits (`max`, `tiny`, `eps`, `dig`, ...).
#[allow(unused_imports)]
use crate::prelude::*;

pub use crate::metadata::{field, text, type_name};

use super::token::{Arg, CgError, CgResult, Env, sympify_arg};
use super::{CodegenClass, codegen_class};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::{Error, Func};

fn value_error(m: impl Into<String>) -> CgError {
    CgError::Core(Error::InvalidArgument(m.into()))
}

/// The predefined types of `sympy.codegen.ast`, by name: `(class, name,
/// nbits, nmant, nexp)`.
pub const PREDEFINED: &[(CodegenClass, &str, u32, u32, u32)] = {
    use CodegenClass as K;
    &[
        (K::IntBaseType, "intc", 0, 0, 0),
        (K::IntBaseType, "intp", 0, 0, 0),
        (K::SignedIntType, "int8", 8, 0, 0),
        (K::SignedIntType, "int16", 16, 0, 0),
        (K::SignedIntType, "int32", 32, 0, 0),
        (K::SignedIntType, "int64", 64, 0, 0),
        (K::UnsignedIntType, "uint8", 8, 0, 0),
        (K::UnsignedIntType, "uint16", 16, 0, 0),
        (K::UnsignedIntType, "uint32", 32, 0, 0),
        (K::UnsignedIntType, "uint64", 64, 0, 0),
        (K::FloatType, "float16", 16, 10, 5),
        (K::FloatType, "float32", 32, 23, 8),
        (K::FloatType, "float64", 64, 52, 11),
        (K::FloatType, "float80", 80, 63, 15),
        (K::FloatType, "float128", 128, 112, 15),
        (K::FloatType, "float256", 256, 236, 19),
        (K::ComplexType, "complex64", 64, 23, 8),
        (K::ComplexType, "complex128", 128, 52, 11),
        (K::Type, "untyped", 0, 0, 0),
        (K::FloatBaseType, "real", 0, 0, 0),
        (K::IntBaseType, "integer", 0, 0, 0),
        (K::ComplexBaseType, "complex", 0, 0, 0),
        (K::Type, "bool", 0, 0, 0),
    ]
};

/// `Type.from_expr(expr)`.
pub fn from_arg(ctx: &Context, a: &Arg) -> CgResult<Expr> {
    use crate::assume::{Fact, ask};
    let named = |n| Ok(ctx.codegen_predefined_type(n).expect("predefined"));
    match a {
        Arg::Bool(_) => return named("integer"),
        Arg::Expr(e) => {
            if let Node::Number(crate::Number::Float(_)) = e.node() {
                return named("real");
            }
            if matches!(e.node(), Node::Number(crate::Number::Integer(_)))
                || ask(e, Fact::Integer) == Some(true)
            {
                return named("integer");
            }
            if ask(e, Fact::Real) == Some(true) {
                return named("real");
            }
            if ask(e, Fact::Complex) == Some(true) {
                return named("complex");
            }
            if matches!(e.node(), Node::Compound(k, _) if k.is_relational()) {
                return named("bool");
            }
        }
        _ => {}
    }
    Err(value_error("Could not deduce type from expr."))
}

/// What a cast gives: an expression, or a Python `float` (`float(oo)`).
#[derive(Clone, Debug)]
pub enum Cast {
    Expr(Expr),
    Float(f64),
}

fn int_field(t: &Expr, name: &str) -> Option<i64> {
    field(t, name)?.as_number()?.as_integer()?.to_i64()
}

fn two_pow(ctx: &Context, e: &Expr) -> CgResult<Expr> {
    Ok(ctx.pow(&ctx.int(2), e)?)
}

/// `FloatType.max_exponent`: `2**(nexp - 1)`.
pub fn max_exponent(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nexp = field(t, "nexp").ok_or_else(|| value_error("not a FloatType"))?;
    two_pow(ctx, &ctx.sub(nexp, &ctx.one())?)
}

/// `FloatType.min_exponent`: `3 - max_exponent`.
pub fn min_exponent(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    Ok(ctx.sub(&ctx.int(3), &max_exponent(ctx, t)?)?)
}

/// `FloatType.max`: `(1 - 2**-(nmant + 1))*2**max_exponent`.
pub fn float_max(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nmant = field(t, "nmant").ok_or_else(|| value_error("not a FloatType"))?;
    let e = ctx.neg(&ctx.add([nmant.clone(), ctx.one()])?)?;
    let a = ctx.sub(&ctx.one(), &two_pow(ctx, &e)?)?;
    Ok(ctx.mul([a, two_pow(ctx, &max_exponent(ctx, t)?)?])?)
}

/// `FloatType.tiny`: `2**(min_exponent - 1)`.
pub fn tiny(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    two_pow(ctx, &ctx.sub(&min_exponent(ctx, t)?, &ctx.one())?)
}

/// `FloatType.eps`: `2**(-nmant)`.
pub fn eps(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nmant = field(t, "nmant").ok_or_else(|| value_error("not a FloatType"))?;
    two_pow(ctx, &ctx.neg(nmant)?)
}

/// `log(2)/log(10)` times `x`, plus `extra`, rounded with `f` (`floor`
/// or `ceiling`).
fn log10_2_scaled(ctx: &Context, x: &Expr, extra: i64, f: Func) -> CgResult<Expr> {
    let l2 = ctx.func(Func::Log, &[ctx.int(2)])?;
    let l10 = ctx.func(Func::Log, &[ctx.int(10)])?;
    let v = ctx.add([ctx.div(&ctx.mul([x.clone(), l2])?, &l10)?, ctx.int(extra)])?;
    Ok(ctx.func(f, &[v])?)
}

/// `FloatType.dig`: `floor(nmant*log(2)/log(10))`.
pub fn dig(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nmant = field(t, "nmant").ok_or_else(|| value_error("not a FloatType"))?;
    log10_2_scaled(ctx, nmant, 0, Func::Floor)
}

/// `FloatType.decimal_dig`: `ceiling((nmant + 1)*log(2)/log(10) + 1)`.
pub fn decimal_dig(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nmant = field(t, "nmant").ok_or_else(|| value_error("not a FloatType"))?;
    log10_2_scaled(ctx, &ctx.add([nmant.clone(), ctx.one()])?, 1, Func::Ceiling)
}

/// `_SizedIntType.min`.
pub fn int_min(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nbits = field(t, "nbits").ok_or_else(|| value_error("not a sized integer type"))?;
    if codegen_class(t) == Some(CodegenClass::UnsignedIntType) {
        return Ok(ctx.zero());
    }
    Ok(ctx.neg(&two_pow(ctx, &ctx.sub(nbits, &ctx.one())?)?)?)
}

/// `_SizedIntType.max`.
pub fn int_max(ctx: &Context, t: &Expr) -> CgResult<Expr> {
    let nbits = field(t, "nbits").ok_or_else(|| value_error("not a sized integer type"))?;
    if codegen_class(t) == Some(CodegenClass::UnsignedIntType) {
        return Ok(ctx.sub(&two_pow(ctx, nbits)?, &ctx.one())?);
    }
    Ok(ctx.sub(&two_pow(ctx, &ctx.sub(nbits, &ctx.one())?)?, &ctx.one())?)
}

/// `bool(a < b)`.
fn lt(ctx: &Context, a: &Expr, b: &Expr) -> CgResult<bool> {
    let r = ctx.relational(Compound::StrictLessThan, a, b)?;
    match r.node() {
        Node::Special(Special::True) => Ok(true),
        Node::Special(Special::False) => Ok(false),
        _ => Err(CgError::Core(Error::Type(
            "cannot determine truth value of Relational".into(),
        ))),
    }
}

/// `'%d' % x`: the integer part of a number.
fn pct_d(x: &Expr) -> String {
    match x.as_number() {
        Some(n) => {
            let v = n.exact_value();
            v.trunc().to_integer().to_string()
        }
        None => crate::display::to_str(x),
    }
}

/// `int(value)` of a value a cast is given.
fn int_of(ctx: &Context, a: &Arg) -> CgResult<Expr> {
    match a {
        Arg::Bool(b) => Ok(ctx.integer(*b as i64)),
        Arg::Str(s) => s
            .trim()
            .parse::<crate::Integer>()
            .map(|i| ctx.integer(i))
            .map_err(|_| value_error(format!("invalid literal for int() with base 10: '{s}'"))),
        Arg::Expr(e) => match e.as_number() {
            Some(n) => {
                let v = n.exact_value();
                Ok(ctx.integer(crate::Integer::from_big(v.trunc().to_integer())))
            }
            None => Err(CgError::Core(Error::Type(format!(
                "Cannot convert {} to int",
                crate::display::to_str(e)
            )))),
        },
        _ => Err(CgError::Core(Error::Type(
            "int() argument must be a string, a bytes-like object or a real number".into(),
        ))),
    }
}

/// `Float(value)` of a `FloatBaseType`'s cast.
fn float_of(ctx: &Context, v: &Expr) -> CgResult<Expr> {
    match v.node() {
        Node::Number(crate::Number::Float(_)) => Ok(v.clone()),
        Node::Number(n) => Ok(ctx.number(crate::Number::Float(n.to_float(53)))),
        _ => Err(CgError::Core(Error::Type(format!(
            "Cannot convert {} to Float",
            crate::display::to_str(v)
        )))),
    }
}

/// `FloatType.cast_nocheck(value)` of a sympified value.
fn float_type_cast(ctx: &Context, t: &Expr, v: &Expr) -> CgResult<Cast> {
    match v.node() {
        Node::Special(Special::Infinity) => return Ok(Cast::Float(f64::INFINITY)),
        Node::Special(Special::NegativeInfinity) => return Ok(Cast::Float(f64::NEG_INFINITY)),
        Node::Number(crate::Number::Float(f)) if f.value().is_infinite() => {
            return Ok(Cast::Float(f.value()));
        }
        _ => {}
    }
    let dd = decimal_dig(ctx, t)?;
    let dd = dd
        .as_number()
        .and_then(|n| n.as_integer())
        .and_then(|i| i.to_i64())
        .ok_or_else(|| value_error("decimal_dig is not an integer"))?;
    let ev = ctx
        .evalf(v, dd, &crate::EvalfOptions::default())
        .map_err(|e| value_error(format!("{e:?}")))?;
    let s = crate::display::to_str(&ev);
    let prec = crate::dps_to_prec(dd);
    use crate::bela_mp::{Rnd, mpf};
    if s == "nan" {
        return Ok(Cast::Expr(ctx.special(Special::NaN)));
    }
    let m = mpf::from_str(&s, prec, Rnd::Nearest)
        .map_err(|_| value_error(format!("string-float not recognized: {s}")))?;
    Ok(Cast::Expr(ctx.float_mpf(m, prec, false)))
}

fn cast_expr(c: Cast, ctx: &Context) -> Expr {
    match c {
        Cast::Expr(e) => e,
        Cast::Float(f) => ctx.float(f),
    }
}

/// `type.cast_nocheck(value)`.
pub fn cast_nocheck(ctx: &Context, t: &Expr, value: &Arg, env: &dyn Env) -> CgResult<Cast> {
    let c = codegen_class(t).ok_or_else(|| value_error("not a Type"))?;
    if c.is_subclass(CodegenClass::IntBaseType) {
        return Ok(Cast::Expr(int_of(ctx, value)?));
    }
    let v = sympify_arg(ctx, value.clone(), env)?;
    if c.is_subclass(CodegenClass::ComplexBaseType) {
        // `super().cast_nocheck(re(value)) + super().cast_nocheck(im(value))*1j`
        let part = |p: Expr| -> CgResult<Expr> {
            if c == CodegenClass::ComplexType {
                Ok(cast_expr(float_type_cast(ctx, t, &p)?, ctx))
            } else {
                float_of(ctx, &p)
            }
        };
        let re = part(ctx.func(Func::Re, std::slice::from_ref(&v))?)?;
        let im = part(ctx.func(Func::Im, std::slice::from_ref(&v))?)?;
        let j = ctx.mul([ctx.float(1.0), ctx.special(Special::ImaginaryUnit)])?;
        return Ok(Cast::Expr(ctx.add([re, ctx.mul([im, j])?])?));
    }
    if c == CodegenClass::FloatType {
        return float_type_cast(ctx, t, &v);
    }
    if c.is_subclass(CodegenClass::FloatBaseType) {
        return Ok(Cast::Expr(float_of(ctx, &v)?));
    }
    Err(CgError::Core(Error::Attribute(format!(
        "'{}' object has no attribute 'cast_nocheck'",
        c.name()
    ))))
}

/// `FloatType._check(value)`.
fn float_check(ctx: &Context, t: &Expr, value: &Expr) -> CgResult<()> {
    let max = float_max(ctx, t)?;
    let neg_max = ctx.neg(&max)?;
    if lt(ctx, value, &neg_max)? {
        return Err(value_error(format!(
            "Value is too small: {} < {}",
            pct_d(value),
            pct_d(&neg_max)
        )));
    }
    if lt(ctx, &max, value)? {
        return Err(value_error(format!(
            "Value is too big: {} > {}",
            pct_d(value),
            pct_d(&max)
        )));
    }
    let a = ctx.func(Func::Abs, std::slice::from_ref(value))?;
    if lt(ctx, &a, &tiny(ctx, t)?)? {
        return Err(value_error(
            "Smallest (absolute) value for data type bigger than new value.",
        ));
    }
    Ok(())
}

/// `type._check(value)`.
fn check(ctx: &Context, t: &Expr, value: &Expr) -> CgResult<()> {
    let Some(c) = codegen_class(t) else {
        return Ok(());
    };
    if c.is_subclass(CodegenClass::SizedIntType) {
        let (min, max) = (int_min(ctx, t)?, int_max(ctx, t)?);
        if lt(ctx, value, &min)? {
            return Err(value_error(format!(
                "Value is too small: {} < {}",
                pct_d(value),
                pct_d(&min)
            )));
        }
        if lt(ctx, &max, value)? {
            return Err(value_error(format!(
                "Value is too big: {} > {}",
                pct_d(value),
                pct_d(&max)
            )));
        }
        return Ok(());
    }
    if c == CodegenClass::ComplexType {
        let re = ctx.func(Func::Re, std::slice::from_ref(value))?;
        let im = ctx.func(Func::Im, std::slice::from_ref(value))?;
        float_check(ctx, t, &re)?;
        return float_check(ctx, t, &im);
    }
    if c == CodegenClass::FloatType {
        return float_check(ctx, t, value);
    }
    Ok(())
}

/// `type.cast_check(value, rtol, atol)`.
pub fn cast_check(
    ctx: &Context,
    t: &Expr,
    value: &Arg,
    rtol: Option<Expr>,
    atol: Option<Expr>,
    env: &dyn Env,
) -> CgResult<Cast> {
    let c = codegen_class(t).ok_or_else(|| value_error("not a Type"))?;
    let val = sympify_arg(ctx, value.clone(), env)?;
    let rtol = match rtol {
        Some(r) => r,
        None if c.is_float_type() => {
            let dd = decimal_dig(ctx, t)?;
            let ten = ctx.pow(&ctx.int(10), &ctx.neg(&dd)?)?;
            ctx.mul([ctx.float(2.0), ten])?
        }
        None => ctx.float(1e-15),
    };
    let atol = atol.unwrap_or_else(|| ctx.zero());
    let new_val = cast_nocheck(ctx, t, value, env)?;
    let nv = cast_expr(new_val.clone(), ctx);
    check(ctx, t, &nv)?;
    let delta = ctx.sub(&nv, &val)?;
    let tol = ctx.add([
        atol,
        ctx.mul([rtol, ctx.func(Func::Abs, std::slice::from_ref(&val))?])?,
    ])?;
    let ad = ctx.func(Func::Abs, &[delta])?;
    if lt(ctx, &tol, &ad)? {
        return Err(value_error(
            "Casting gives a significantly different value.",
        ));
    }
    Ok(new_val)
}

/// `Node.attr_params(looking_for)`: the parameters of the attribute named
/// `looking_for`, if the node has one.
pub fn attr_params(e: &Expr, looking_for: &str) -> Option<Expr> {
    let attrs = field(e, "attrs")?;
    attrs
        .args()
        .iter()
        .find(|a| field(a, "name").and_then(text) == Some(looking_for))
        .and_then(|a| field(a, "parameters").cloned())
}

/// Whether `t` is a `FloatType` with the given `nbits`, `nmant` and
/// `nexp`.
pub fn float_type_bits(t: &Expr) -> Option<(i64, i64, i64)> {
    Some((
        int_field(t, "nbits")?,
        int_field(t, "nmant")?,
        int_field(t, "nexp")?,
    ))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TypesContext {
    /// The predefined type named `name` (`float64`, `real`, `bool`, ...;
    /// `complex_` is named `complex`, `bool_` `bool`).
    fn codegen_predefined_type(&self, name: &str) -> Option<Expr>;
}

impl TypesContext for crate::Context {
    fn codegen_predefined_type(&self, name: &str) -> Option<Expr> {
        let &(c, n, nbits, nmant, nexp) = PREDEFINED.iter().find(|t| t.1 == name)?;
        let s = self.codegen_string(CodegenClass::String, n);
        Some(match c {
            CodegenClass::SignedIntType | CodegenClass::UnsignedIntType => {
                self.codegen(c, vec![s, self.integer(nbits as i64)])
            }
            CodegenClass::FloatType | CodegenClass::ComplexType => self.codegen(
                c,
                vec![
                    s,
                    self.integer(nbits as i64),
                    self.integer(nmant as i64),
                    self.integer(nexp as i64),
                ],
            ),
            _ => self.codegen(c, vec![s]),
        })
    }
}
