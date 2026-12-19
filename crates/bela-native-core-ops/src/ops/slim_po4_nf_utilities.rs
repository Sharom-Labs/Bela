//! Number-field utility validation and isolating-interval control flow.
use super::{slim_po4_nf_modules as modules, slim_po4_source_types as source};
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::raw_ops::binary;
use crate::{Args, Arith, Ctx, Result, Value};
use num_bigint::BigInt;
use std::sync::Arc;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::Dom;
fn is_int(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    Ok(Value::Bool(
        source::builtin(c, &value, "int")? || source::of_type(c, &value, &Dom::ZZ)?,
    ))
}
fn supplement(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = super::slim_po4_matrix_input::domain_matrix(c, &a.value(0))?;
    let result = bela_polys::numberfields::utilities::supplement_a_subspace(&matrix)
        .map_err(|e| modules::error(c, e))?;
    Ok(Value::DomainMatrix(Arc::new(result)))
}
fn holds(c: &Ctx<'_>, alg: &Value, a: &Value, b: &Value, digits: usize) -> Result<bool> {
    let value = attr::call(c, alg, "evalf", vec![Value::int_u64(digits as u64)])?;
    let rational = super::slim_po4_source_types::global_value(
        c,
        "sympy",
        "Rational",
        Value::Class("Rational".into()),
    )?;
    let exponent = digits.checked_sub(5).and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| bela_core::Error::Overflow("number field decimal precision out of range".into()))?;
    let denominator = BigInt::from(10).pow(exponent);
    let error = if c.host.exports_containers() {
        super::slim_po4_source_types::construct(
            c,
            &rational,
            vec![Value::int(1), Value::Int(denominator.into())],
            vec![],
        )?
    } else {
        crate::ops::polys::nf_algebraic_support9::table(
            c,
            "Rational.__new__",
            vec![
                Value::Class("Rational".into()),
                Value::int(1),
                Value::Int(denominator.into()),
            ],
            vec![],
        )?
    };
    let absolute = if c.host.exports_containers() {
        attr::call(c, &value, "__abs__", vec![])?
    } else {
        Value::Expr(c.core.func(bela_core::Func::Abs, &[c.convert(&value)?])?)
    };
    let scale = binary(c, Arith::Add, &absolute, &Value::int(1))?;
    let error = binary(c, Arith::Mul, &error, &scale)?;
    let lower = binary(c, Arith::Sub, &value, &error)?;
    if !c.host.compare("<=", a, &lower)? {
        return Ok(false);
    }
    c.host
        .compare("<=", &binary(c, Arith::Add, &value, &error)?, b)
}
fn isolate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let fast = source::boolean(c, &a.value(2), "fast")?;
    let namespace = source::module(c, "sympy")?;
    let alg = if let Some(module) = &namespace {
        attr::call(c, module, "sympify", vec![a.value(0)])?
    } else {
        base::call_global(
            c,
            "sympy",
            "sympify",
            vec![a.value(0)],
            vec![],
            |c, args| c.host.sympify(c.core, &args[0]),
        )?
    };
    if c.host.truthy(&attr::get(c, &alg, "is_Rational")?)? {
        return Ok(Value::Tuple(vec![alg.clone(), alg]));
    }
    if !c.host.truthy(&attr::get(c, &alg, "is_real")?)? {
        return Err(crate::NativeError::raised(
            c,
            "builtins",
            "NotImplementedError",
            vec![Value::str("complex algebraic numbers are not supported")],
        ));
    }
    let minpoly = if let Some(module) = &namespace {
        attr::get(c, module, "minpoly")?
    } else {
        super::slim_po4_source_types::global_value(
            c,
            "sympy",
            "minpoly",
            Value::Builtin("minpoly"),
        )?
    };
    let polynomial = if c.host.exports_containers() {
        super::slim_po4_source_types::construct(
            c,
            &minpoly,
            vec![alg.clone()],
            vec![("polys".into(), Value::Bool(true))],
        )?
    } else {
        crate::ops::polys::nf_algebraic_support9::table(
            c,
            "minimal_polynomial",
            vec![alg.clone()],
            vec![("polys".into(), Value::Bool(true))],
        )?
    };
    let intervals = if c.host.exports_containers() {
        let intervals_method = attr::get(c, &polynomial, "intervals")?;
        super::slim_po4_source_types::construct(
            c,
            &intervals_method,
            vec![],
            vec![("sqf".into(), Value::Bool(true))],
        )?
    } else {
        crate::ops::polys::nf_module9::method_kw(
            c,
            &polynomial,
            "intervals",
            vec![],
            vec![("sqf".into(), Value::Bool(true))],
        )?
    };
    let intervals = source::pairs(c, &intervals)?;
    let mut digits = 15;
    let (left, right) = 'found: loop {
        for (left, right) in &intervals {
            if holds(c, &alg, left, right, digits)? {
                break 'found (left.clone(), right.clone());
            }
        }
        digits *= 2;
    };
    let eps = a.value(1);
    if crate::ops::polys::nf_algint_support9::none(c, &eps) {
        return Ok(Value::Tuple(vec![left, right]));
    }
    let value = if c.host.exports_containers() {
        let method = attr::get(c, &polynomial, "refine_root")?;
        super::slim_po4_source_types::construct(
            c,
            &method,
            vec![left, right],
            vec![("eps".into(), eps), ("fast".into(), Value::Bool(fast))],
        )?
    } else {
        crate::ops::polys::nf_module9::method_kw(
            c,
            &polynomial,
            "refine_root",
            vec![left, right],
            vec![("eps".into(), eps), ("fast".into(), Value::Bool(fast))],
        )?
    };
    Ok(Value::Tuple(source::pair(c, &value)?.to_vec()))
}
pub static IS_INT: Op = Op::function(
    "is_int",
    "sympy.polys.numberfields.utilities.is_int",
    &[pos("c", Ty::Any)],
    Ty::Any,
    is_int,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::IS_INT);
pub static SUPPLEMENT: Op = Op::function(
    "supplement_a_subspace",
    "sympy.polys.numberfields.utilities.supplement_a_subspace",
    &[pos("M", Ty::Any)],
    Ty::Any,
    supplement,
)
.borrow_objects()
.source_documentation(super::slim_po4_docs::SUPPLEMENT);
pub static ISOLATE: Op = Op::function(
    "isolate",
    "sympy.polys.numberfields.utilities.isolate",
    &[
        pos("alg", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    isolate,
)
.borrow_objects();
crate::register_ops!(IS_INT, SUPPLEMENT, ISOLATE);
