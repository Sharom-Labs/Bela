//! Shared-table operations of `sympy.codegen.cfunctions` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

/// `eval(cls, arg)`
pub static LOG1P_EVAL: Op = Op::method(
    "log1p.eval",
    "sympy.codegen.cfunctions.log1p.eval",
    "log1p",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    log1p_eval,
)
.classmethod()
.borrow_objects();

fn log1p_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate(c, a, bela_core::Func::Log1p)
}

/// `eval(cls, arg)`
pub static LOG2_EVAL: Op = Op::method(
    "log2.eval",
    "sympy.codegen.cfunctions.log2.eval",
    "log2",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    log2_eval,
)
.classmethod()
.borrow_objects();

fn log2_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate(c, a, bela_core::Func::Log2)
}

/// `eval(cls, arg)`
pub static LOG10_EVAL: Op = Op::method(
    "log10.eval",
    "sympy.codegen.cfunctions.log10.eval",
    "log10",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    log10_eval,
)
.classmethod()
.borrow_objects();

fn log10_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate(c, a, bela_core::Func::Log10)
}

/// `eval(cls, arg)`
pub static ISNAN_EVAL: Op = Op::method(
    "isnan.eval",
    "sympy.codegen.cfunctions.isnan.eval",
    "isnan",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    isnan_eval,
)
.classmethod()
.borrow_objects();

fn isnan_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate(c, a, bela_core::Func::Isnan)
}

/// `eval(cls, arg)`
pub static ISINF_EVAL: Op = Op::method(
    "isinf.eval",
    "sympy.codegen.cfunctions.isinf.eval",
    "isinf",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    isinf_eval,
)
.classmethod()
.borrow_objects();

fn isinf_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    evaluate(c, a, bela_core::Func::Isinf)
}

/// `fdiff(self, argindex=1)`
pub static EXP2_FDIFF: Op = Op::method(
    "exp2.fdiff",
    "sympy.codegen.cfunctions.exp2.fdiff",
    "exp2",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    exp2_fdiff,
)
.borrow_objects();

fn exp2_fdiff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    derivative(c, a, false)
}

/// `fdiff(self, argindex=1)`
pub static FMA_FDIFF: Op = Op::method(
    "fma.fdiff",
    "sympy.codegen.cfunctions.fma.fdiff",
    "fma",
    &[pos("self", Ty::Any), opt("argindex", Ty::Any, Lit::Int(1))],
    Ty::Any,
    fma_fdiff,
)
.borrow_objects();

fn fma_fdiff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    derivative(c, a, true)
}

crate::register_ops! {
    LOG1P_EVAL,
    LOG2_EVAL,
    LOG10_EVAL,
    ISNAN_EVAL,
    ISINF_EVAL,
    EXP2_FDIFF,
    FMA_FDIFF,
}

// Canonical expression facts are engine data. Foreign inputs are deliberately
// not sympified before the source's short-circuit property reads.
fn flag(c: &Ctx<'_>, v: &Value, name: &str) -> Result<bool> {
    use bela_core::{
        Node,
        assume::{Fact, ask},
        number::Number,
    };
    if let Value::Expr(e) = v {
        return Ok(match name {
            "is_number" => bela_core::assume::is_number(e),
            "is_Rational" => matches!(
                e.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ),
            "is_Float" => matches!(e.as_number(), Some(Number::Float(_))),
            "is_Pow" => matches!(e.node(), Node::Pow(_)),
            "is_infinite" => ask(e, Fact::Infinite) == Some(true),
            "is_finite" => ask(e, Fact::Finite) == Some(true),
            _ => unreachable!(),
        });
    }
    let field = c.host.get_attr(v, name)?;
    c.truthy(&field)
}
fn evaluated(c: &Ctx<'_>, f: bela_core::Func, x: &Value) -> Result<Value> {
    let expression = c.sympify_expr(x)?;
    Ok(c.core
        .func_eval(f, &[expression])?
        .map_or(Value::None, Value::Expr))
}
fn evaluate(c: &Ctx<'_>, a: &Args, f: bela_core::Func) -> Result<Value> {
    use bela_core::{Func, Node, Special};
    let x = a.value(1);
    match f {
        Func::Isinf => {
            if flag(c, &x, "is_infinite")? {
                return Ok(Value::Expr(c.core.boolean(true)));
            }
            if flag(c, &x, "is_finite")? {
                return Ok(Value::Expr(c.core.boolean(false)));
            }
            Ok(Value::None)
        }
        Func::Isnan => {
            let nan = if matches!(x, Value::Foreign(_)) {
                let constants =
                    c.host
                        .module_value("sympy.codegen.cfunctions", "S", Value::None)?;
                c.host.borrow_attr(&constants, "NaN")?
            } else {
                Value::Expr(c.core.special(Special::NaN))
            };
            if c.host.same_object(&x, &nan) {
                return Ok(Value::Expr(c.core.boolean(true)));
            }
            if flag(c, &x, "is_number")? {
                return Ok(Value::Expr(c.core.boolean(false)));
            }
            Ok(Value::None)
        }
        Func::Log2 | Func::Log10 => {
            if flag(c, &x, "is_number")? {
                return evaluated(c, f, &x);
            }
            if !flag(c, &x, "is_Pow")? {
                return Ok(Value::None);
            }
            let (base, exponent) = if let Value::Expr(e) = &x {
                let Node::Pow([b, e]) = e.node() else {
                    unreachable!()
                };
                (Value::Expr(b.clone()), Value::Expr(e.clone()))
            } else {
                (
                    c.host.borrow_attr(&x, "base")?,
                    c.host.borrow_attr(&x, "exp")?,
                )
            };
            if c.host.eq(
                &base,
                &Value::Expr(c.core.integer(if f == Func::Log2 { 2 } else { 10 })),
            )? {
                Ok(exponent)
            } else {
                Ok(Value::None)
            }
        }
        Func::Log1p => {
            let rational = flag(c, &x, "is_Rational")?;
            if rational || !flag(c, &x, "is_Float")? {
                let sum =
                    crate::raw_ops::binary(c, crate::Arith::Add, &x, &Value::Expr(c.core.one()))?;
                let e = c.sympify_expr(&sum)?;
                return if rational {
                    Ok(Value::Expr(c.core.func(Func::Log, &[e])?))
                } else {
                    Ok(c.core
                        .func_eval(Func::Log, &[e])?
                        .map_or(Value::None, Value::Expr))
                };
            }
            if flag(c, &x, "is_number")? {
                evaluated(c, f, &x)
            } else {
                Ok(Value::None)
            }
        }
        _ => unreachable!(),
    }
}
fn derivative(c: &Ctx<'_>, a: &Args, fma: bool) -> Result<Value> {
    let this = a.value(0);
    let index = a.value(1);
    if fma {
        if c.host.eq(&index, &Value::int(1))? || c.host.eq(&index, &Value::int(2))? {
            let args = c.host.borrow_attr(&this, "args")?;
            let position = crate::raw_ops::binary(c, crate::Arith::Sub, &Value::int(2), &index)?;
            return c.host.item_object(c, &args, &position);
        }
        if c.host.eq(&index, &Value::int(3))? {
            return Ok(Value::Expr(c.core.one()));
        }
    } else if c.host.eq(&index, &Value::int(1))? {
        return crate::raw_ops::binary(
            c,
            crate::Arith::Mul,
            &this,
            &Value::Expr(c.core.func(bela_core::Func::Log, &[c.core.integer(2)])?),
        );
    }
    Err(Error::InvalidArgument(format!(
        "{}{} for Function {}",
        bela_core::ARGUMENT_INDEX_ERROR,
        c.host.to_str(&index)?,
        c.host.to_str(&this)?
    ))
    .into())
}
