//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{attr, base, class, instance, list, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub const MODULE: &str = "sympy.polys.numberfields.modules";
pub fn get(c: &Ctx<'_>, v: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers() {
        // The C expression factory can carry a Poly node rather than the
        // mathematical-value wrapper. Use its existing canonical codec.
        if matches!(v, Value::Expr(_))
            && let Some((poly, pure)) = c.poly_of(v)?
        {
            let value = Value::Poly(std::sync::Arc::new(crate::value::PolyValue { poly, pure }));
            return attr::get(c, &value, name);
        }
        match (v, name) {
            (Value::Payload(__n16_payload_0), "shape")
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let m = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                {
                    let (m, n) = m.shape();
                    return Ok(Value::Tuple(vec![
                        Value::int(m as i64),
                        Value::int(n as i64),
                    ]));
                }
            }
            (Value::Payload(__n16_payload_0), "domain")
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let m = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                return Ok(Value::Domain(m.dom().clone()));
            }
            (Value::Payload(__n16_payload_0), "mod")
                if crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| {
                        matches!(__n16_data, bela_polys::domain::Dom::FF(_))
                    }) =>
            {
                let bela_polys::domain::Dom::FF(f) = crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                {
                    return Ok(Value::Int(bela_core::Integer::from(f.p.clone())));
                }
            }
            _ => {}
        }
    }
    attr::get(c, v, name)
}
// A source except-clause: inspect a retained runtime exception as data,
// without replacing/reconstructing the exception that will propagate.
pub fn is_bad_input(c: &Ctx<'_>, error: &crate::NativeError) -> Result<bool> {
    if let crate::NativeError::Core(Error::Foreign(foreign)) = error {
        let value = c
            .host
            .error_value(crate::NativeError::Core(Error::Foreign(foreign.clone())))?;
        let class = base::global_value(
            c,
            MODULE,
            "DMBadInputError",
            Value::Class("DMBadInputError".into()),
        )?;
        return c.host.instance_of(&value, &class);
    }
    Ok(crate::exception_class(error) == Some("DMBadInputError"))
}
pub fn set(c: &Ctx<'_>, v: &Value, name: &str, x: Value) -> Result<()> {
    attr::set(c, v, name, x)
}
pub fn method(c: &Ctx<'_>, v: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    method_kw(c, v, name, args, vec![])
}
pub fn method_lazy(
    c: &Ctx<'_>,
    v: &Value,
    name: &str,
    args: impl FnOnce() -> Result<Vec<Value>>,
) -> Result<Value> {
    if !c.host.exports_containers()
        && (match &(v) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        })
    {
        return method(c, v, name, args()?);
    }
    attr::call_lazy(c, v, name, args)
}
pub fn method_kw(
    c: &Ctx<'_>,
    v: &Value,
    name: &str,
    args: Vec<Value>,
    kw: Vec<(String, Value)>,
) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_method_preserving(v, name, args, kw);
    }

    {
        // These are existing immutable mathematical values, not storage for
        // any of the migrated numberfield classes. Dispatch their mathematics
        // to the shared table; ordinary instances keep live method lookup.
        let owner = match v {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("DomainMatrix")
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("Poly")
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DENSE_POLYNOMIAL
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("DMP")
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ANP
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::ANP
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("ANP")
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some("Domain")
            }
            _ => None,
        };
        if let Some(owner) = owner {
            let op = crate::find(&format!("{owner}.{name}")).ok_or_else(|| {
                Error::Unsupported(format!("shared mathematical method {owner}.{name}"))
            })?;
            let mut positional = vec![v.clone()];
            positional.extend(args);
            return table_call(c, op, positional, kw);
        }
    }
    attr::call_kw(c, v, name, args, kw)
}
pub fn table_call(
    c: &Ctx<'_>,
    op: &'static Op,
    args: Vec<Value>,
    kw: Vec<(String, Value)>,
) -> Result<Value> {
    let adapt = |v| {
        if op.borrow_objects {
            Ok(v)
        } else {
            crate::object::argument::adapt(c, v)
        }
    };
    let args = args.into_iter().map(adapt).collect::<Result<Vec<_>>>()?;
    let kw = kw
        .into_iter()
        .map(|(k, v)| Ok((k, adapt(v)?)))
        .collect::<Result<Vec<_>>>()?;
    let bound = crate::bind(op, args, kw.iter().map(|(k, v)| (k.as_str(), v.clone())))?;
    op.run(c, &bound)
}
pub fn matrix_class(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let cls = base::global_value(
            c,
            MODULE,
            "DomainMatrix",
            Value::Class("DomainMatrix".into()),
        )?;
        return method(c, &cls, name, args);
    }
    let op = crate::find(&format!("DomainMatrix.{name}"))
        .ok_or_else(|| Error::Unsupported(format!("DomainMatrix.{name}")))?;
    let mut positional = vec![Value::Class("DomainMatrix".into())];
    positional.extend(args);
    table_call(c, op, positional, vec![])
}
pub fn column(c: &Ctx<'_>, matrix: &Value, index: Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(m) = crate::models::transport::domain_matrix(&(matrix))
    {
        let (rows, cols) = m.shape();
        let mut col = c.index(&index, "index")?;
        if col < 0 {
            col += cols as i64
        }
        if col < 0 || col >= cols as i64 {
            return Err(Error::Index("Column index out of range".into()).into());
        }
        return Ok(Value::DomainMatrix(std::sync::Arc::new(
            m.extract(&(0..rows).collect::<Vec<_>>(), &[col as usize]),
        )));
    }
    slot::get_item(
        c,
        matrix,
        &Value::Tuple(vec![
            Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: Value::None,
                stop: Value::None,
                step: Value::None,
                original: None,
            })),
            index,
        ]),
    )
}

// Consume the general numeric-slot protocol. The fallback is the existing
// mathematical kernel, not a second implementation of operator dispatch.
pub fn inplace_add(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    match c.host.inplace_operator("+", a, b)? {
        Some(value) => Ok(value),
        None => crate::raw_ops::binary(c, crate::Arith::Add, a, b),
    }
}
pub fn inplace_multiply(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    match c.host.inplace_operator("*", a, b)? {
        Some(value) => Ok(value),
        None => multiply(c, a, b),
    }
}
pub fn multiply(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(result) = slot::binary(c, "*", a, b)? {
        return Ok(result);
    }
    if !c.host.exports_containers() {
        match (a, b) {
            (Value::Payload(__n16_payload_0), Value::Payload(__n16_payload_1))
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _))
                    && crate::models::transport::DOMAIN_MATRIX
                        .borrow(&__n16_payload_1)
                        .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_1)
                    .expect("checked descriptor");
                {
                    let unified = method_kw(
                        c,
                        a,
                        "unify",
                        vec![b.clone()],
                        vec![("fmt".into(), Value::str("dense"))],
                    )?;
                    let pair = items(c, &unified)?;
                    return method(c, &pair[0], "matmul", vec![pair[1].clone()]);
                }
            }
            (Value::Payload(__n16_payload_0), _)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                return method(c, a, "scalarmul", vec![b.clone()]);
            }
            (_, Value::Payload(__n16_payload_0))
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                return method(c, b, "rscalarmul", vec![a.clone()]);
            }
            _ => {}
        }
    }
    crate::raw_ops::binary(c, crate::Arith::Mul, a, b)
}
pub fn hnf(c: &Ctx<'_>, matrix: Value, modulus: Value) -> Result<Value> {
    const OP: &str = "dm_normalforms.hermite_normal_form";
    let operation = c.host.module_operation(MODULE, "hermite_normal_form")?;
    let args = vec![matrix];
    let kw = vec![("D".into(), modulus)];
    if matches!(operation, Value::Builtin(_)) {
        table_call(
            c,
            crate::find(OP).ok_or_else(|| Error::Unsupported(OP.into()))?,
            args,
            kw,
        )
    } else {
        c.host.call_kw(&operation, args, kw)
    }
}
pub fn finite_field(c: &Ctx<'_>, modulus: Value) -> Result<Value> {
    base::call_global(c, MODULE, "FF", vec![modulus], vec![], |c, args| {
        let value = &args[0];
        if c.host.compare("<=", value, &Value::int(0))? {
            return Err(Error::InvalidArgument(format!(
                "modulus must be a positive integer, got {}",
                c.host.format_object(value)?
            ))
            .into());
        }
        let integer = c.host.index_integer(value)?;
        Ok(Value::Domain(bela_polys::domain::Dom::FF(
            std::sync::Arc::new(bela_polys::ff::FFDom::new(integer.to_big(), true)),
        )))
    })
}
pub fn inverse_rational(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let domain = base::global_value(c, MODULE, "QQ", Value::Domain(bela_polys::domain::Dom::QQ))?;
    if c.host.exports_containers() {
        let value = base::construct(c, &domain, vec![value.clone()], vec![])?;
        return c
            .host
            .binary_object("/", &Value::int(1), &value)?
            .ok_or_else(|| Error::Unsupported("rational reciprocal".into()).into());
    }
    let qq = bela_polys::domain::Dom::QQ;
    let coef = crate::elements::convert(c, value, &qq)?;
    let inverse = qq.exquo(&qq.one(), &coef).map_err(super::dense::perr)?;
    Ok(Value::element(&qq, inverse))
}
pub fn polynomial(c: &Ctx<'_>, args: Vec<Value>, kw: Vec<(String, Value)>) -> Result<Value> {
    let saved = kw.clone();
    base::call_global(c, MODULE, "Poly", args, kw, |c, args| {
        let mut args = args;
        if let Some(Value::Iter(_)) = args.first() {
            args[0] = Value::List(items(c, &args[0])?);
        }
        let mut positional = vec![Value::Class("Poly".into())];
        positional.extend(args);
        table_call(c, &super::poly_new::POLY_NEW, positional, saved)
    })
}
pub fn poly_floor(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && (match &(a) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        })
    {
        return method(c, a, "quo", vec![b.clone()]);
    }
    crate::raw_ops::floor_divide(c, a, b)
}
pub fn power(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(v) = crate::object::slot::binary(c, "**", a, b)? {
        return Ok(v);
    }
    if let Some(v) = c.host.binary_object("**", a, b)? {
        return Ok(v);
    }
    let expr = c.core.pow(&c.sympify_expr(a)?, &c.sympify_expr(b)?)?;
    let value = Value::Expr(expr);
    if matches!(a, Value::Int(_) | Value::Bool(_))
        && matches!(b, Value::Int(_) | Value::Bool(_))
        && c.host.compare(">=", b, &Value::int(0))?
    {
        return c.host.int(&value).map(Value::Int);
    }
    Ok(value)
}
pub fn equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    if !c.host.exports_containers() {
        if let (Some(a), Some(b)) = (
            crate::models::transport::domain_matrix(&a),
            crate::models::transport::domain_matrix(&b),
        ) {
            return Ok(*a == *b);
        }
        if match &(a) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        } {
            return c.host.truthy(&method(c, a, "eq", vec![b.clone()])?);
        }
    }
    let as_object = |value: &Value| match value {
        Value::List(items) => owned(items.clone()),
        _ => value.clone(),
    };
    crate::object::compare::equal(c, &as_object(a), &as_object(b))
}
pub fn matrix_div(c: &Ctx<'_>, matrix: &Value, divisor: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && (match &(matrix) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        })
    {
        let field = method(c, matrix, "to_field", vec![])?;
        let __n16_source_317 = field;
        let Some(field) = crate::models::transport::domain_matrix(&__n16_source_317) else {
            unreachable!("matrix kernel")
        };
        let qq = bela_polys::domain::Dom::QQ;
        let coef = crate::elements::elem(c, divisor, &qq)?;
        let value = field
            .div_scalar(&coef, &qq)
            .map_err(super::domainmatrix::dm_err)?;
        return Ok(Value::DomainMatrix(std::sync::Arc::new(value)));
    }
    c.host
        .binary_object("/", matrix, divisor)?
        .ok_or_else(|| Error::Unsupported("matrix scalar division".into()).into())
}
pub fn columns_from(c: &Ctx<'_>, matrix: &Value, start: Value) -> Result<Value> {
    let slice = crate::slice::Slice {
        start,
        stop: Value::None,
        step: Value::None,
        original: None,
    };
    if !c.host.exports_containers()
        && let Some(m) = crate::models::transport::domain_matrix(&(matrix))
    {
        use num_traits::ToPrimitive;
        let (rows, cols) = m.shape();
        let (start, stop, _) = slice.indices(c, &num_bigint::BigInt::from(cols))?;
        let start = start
            .to_usize()
            .ok_or_else(|| Error::Overflow("slice index".into()))?;
        let stop = stop
            .to_usize()
            .ok_or_else(|| Error::Overflow("slice index".into()))?;
        return Ok(Value::DomainMatrix(std::sync::Arc::new(m.extract(
            &(0..rows).collect::<Vec<_>>(),
            &(start..stop).collect::<Vec<_>>(),
        ))));
    }
    let all = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
        start: Value::None,
        stop: Value::None,
        step: Value::None,
        original: None,
    }));
    slot::get_item(
        c,
        matrix,
        &Value::Tuple(vec![all, Value::Slice(std::sync::Arc::new(slice))]),
    )
}
pub fn none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}
pub fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    crate::object::iter::items(c, v)
}
pub fn owned(items: Vec<Value>) -> Value {
    Value::Shared(list::new(items).object())
}
pub fn construct(
    c: &Ctx<'_>,
    name: &str,
    args: Vec<Value>,
    kw: Vec<(String, Value)>,
) -> Result<Value> {
    let spec = class::spec(&format!("{MODULE}.{name}"))
        .ok_or_else(|| Error::Unsupported(format!("native class {name}")))?;
    let cls = base::global_value(c, MODULE, name, Value::ClassIdentity(spec.identity()))?;
    base::construct(c, &cls, args, kw)
}
pub fn helper(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let op =
        crate::find(name).ok_or_else(|| Error::Unsupported(format!("shared helper {name}")))?;
    base::call_helper(c, MODULE, name, args, |c, args| {
        c.host.call_operation(c, op, args)
    })
}
pub fn helper_kw(
    c: &Ctx<'_>,
    name: &'static str,
    args: Vec<Value>,
    kw: Vec<(String, Value)>,
) -> Result<Value> {
    if c.host.exports_containers() {
        let function = base::global_value(c, MODULE, name, Value::Builtin(name))?;
        return c.host.call_kw_preserving(&function, args, kw);
    }

    match c.host.module_operation(MODULE, name)? {
        Value::Builtin(_) => table_call(
            c,
            crate::find(name).ok_or_else(|| Error::Unsupported(name.into()))?,
            args,
            kw,
        ),
        other => c.host.call_kw_preserving(&other, args, kw),
    }
}
pub fn is_class(c: &Ctx<'_>, v: &Value, name: &str) -> Result<bool> {
    let spec = class::spec(&format!("{MODULE}.{name}"))
        .ok_or_else(|| Error::Unsupported(format!("native class {name}")))?;
    if c.host.exports_containers() {
        let cls = base::global_value(c, MODULE, name, Value::ClassIdentity(spec.identity()))?;
        return c.host.instance_of(v, &cls);
    }
    Ok(instance::of(v)
        .map(|s| instance::spec(&s))
        .transpose()?
        .is_some_and(|s| class::mro(s).any(|s| std::ptr::eq(s, spec))))
}

use bela_core::Error;

/// `ancestors(self, include_self=False)`
pub static MODULE_ANCESTORS: Op = Op::method(
    "NFModule.ancestors",
    "sympy.polys.numberfields.modules.Module.ancestors",
    "NFModule",
    &[
        pos("self", Ty::Any),
        opt("include_self", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    module_ancestors,
)
.borrow_objects();

fn module_ancestors(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let parent = get(c, &this, "parent")?;
    let ancestors = if none(c, &parent) {
        owned(vec![])
    } else {
        method_kw(
            c,
            &parent,
            "ancestors",
            vec![],
            vec![("include_self".into(), Value::Bool(true))],
        )?
    };
    if c.host.truthy(&a.value(1))? {
        method(c, &ancestors, "append", vec![this])?;
    }
    Ok(ancestors)
}

/// `basis_elements(self)`
pub static MODULE_BASIS_ELEMENTS: Op = Op::method(
    "NFModule.basis_elements",
    "sympy.polys.numberfields.modules.Module.basis_elements",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_basis_elements,
)
.borrow_objects();

fn module_basis_elements(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let n = get(c, &this, "n")?;
    let n =
        c.host.index_integer(&n)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into())
        })?;
    let mut values = vec![];
    for j in 0..n {
        values.push(c.host.call_object(&this, vec![Value::int(j)])?);
    }
    Ok(owned(values))
}

/// `element_from_rational(self, a)`
pub static MODULE_ELEMENT_FROM_RATIONAL: Op = Op::method(
    "NFModule.element_from_rational",
    "sympy.polys.numberfields.modules.Module.element_from_rational",
    "NFModule",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    module_element_from_rational,
)
.borrow_objects();

fn module_element_from_rational(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `endomorphism_ring(self)`
pub static MODULE_ENDOMORPHISM_RING: Op = Op::method(
    "NFModule.endomorphism_ring",
    "sympy.polys.numberfields.modules.Module.endomorphism_ring",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_endomorphism_ring,
)
.borrow_objects();

fn module_endomorphism_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    construct(c, "EndomorphismRing", vec![a.value(0)], vec![])
}

/// `is_compat_col(self, col)`
pub static MODULE_IS_COMPAT_COL: Op = Op::method(
    "NFModule.is_compat_col",
    "sympy.polys.numberfields.modules.Module.is_compat_col",
    "NFModule",
    &[pos("self", Ty::Any), pos("col", Ty::Any)],
    Ty::Any,
    module_is_compat_col,
)
.borrow_objects();

fn module_is_compat_col(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let col = a.value(1);
    let is_matrix = if !c.host.exports_containers() {
        match &(col) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN_MATRIX
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        }
    } else {
        let cls = base::global_value(
            c,
            MODULE,
            "DomainMatrix",
            Value::Class("DomainMatrix".into()),
        )?;
        c.host.instance_of(&col, &cls)?
    };
    if !is_matrix {
        return Ok(Value::Bool(false));
    }
    let shape = get(c, &col, "shape")?;
    let expected = Value::Tuple(vec![get(c, &a.value(0), "n")?, Value::int(1)]);
    if !crate::object::compare::equal(c, &shape, &expected)? {
        return Ok(Value::Bool(false));
    }
    get(c, &get(c, &col, "domain")?, "is_ZZ")
}

/// `mult_tab(self)`
pub static MODULE_MULT_TAB: Op = Op::method(
    "NFModule.mult_tab",
    "sympy.polys.numberfields.modules.Module.mult_tab",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_mult_tab,
)
.borrow_objects();

fn module_mult_tab(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `nearest_common_ancestor(self, other)`
pub static MODULE_NEAREST_COMMON_ANCESTOR: Op = Op::method(
    "NFModule.nearest_common_ancestor",
    "sympy.polys.numberfields.modules.Module.nearest_common_ancestor",
    "NFModule",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    module_nearest_common_ancestor,
)
.borrow_objects();

fn module_nearest_common_ancestor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = method_kw(
        c,
        &a.value(0),
        "ancestors",
        vec![],
        vec![("include_self".into(), Value::Bool(true))],
    )?;
    let right = method_kw(
        c,
        &a.value(1),
        "ancestors",
        vec![],
        vec![("include_self".into(), Value::Bool(true))],
    )?;
    let mut nearest = Value::None;
    let left = crate::object::iter::of(c, &left)?;
    let right = crate::object::iter::of(c, &right)?;
    loop {
        let Some(l) = c.host.next_object(&left)? else {
            break;
        };
        let Some(r) = c.host.next_object(&right)? else {
            break;
        };
        if crate::object::compare::equal(c, &l, &r)? {
            nearest = l
        } else {
            break;
        }
    }
    Ok(nearest)
}

/// `one(self)`
pub static MODULE_ONE: Op = Op::method(
    "NFModule.one",
    "sympy.polys.numberfields.modules.Module.one",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_one,
)
.borrow_objects();

fn module_one(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    method(c, &a.value(0), "element_from_rational", vec![Value::int(1)])
}

/// `power_basis_ancestor(self)`
pub static MODULE_POWER_BASIS_ANCESTOR: Op = Op::method(
    "NFModule.power_basis_ancestor",
    "sympy.polys.numberfields.modules.Module.power_basis_ancestor",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_power_basis_ancestor,
)
.borrow_objects();

fn module_power_basis_ancestor(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if is_class(c, &this, "PowerBasis")? {
        return Ok(this);
    }
    let parent = get(c, &this, "parent")?;
    if !none(c, &parent) {
        return method(c, &parent, "power_basis_ancestor", vec![]);
    }
    Ok(Value::None)
}

/// `represent(self, elt)`
pub static MODULE_REPRESENT: Op = Op::method(
    "NFModule.represent",
    "sympy.polys.numberfields.modules.Module.represent",
    "NFModule",
    &[pos("self", Ty::Any), pos("elt", Ty::Any)],
    Ty::Any,
    module_represent,
)
.borrow_objects();

fn module_represent(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `starts_with_unity(self)`
pub static MODULE_STARTS_WITH_UNITY: Op = Op::method(
    "NFModule.starts_with_unity",
    "sympy.polys.numberfields.modules.Module.starts_with_unity",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_starts_with_unity,
)
.borrow_objects();

fn module_starts_with_unity(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `submodule_from_gens(self, gens, hnf=True, hnf_modulus=None)`
pub static MODULE_SUBMODULE_FROM_GENS: Op = Op::method(
    "NFModule.submodule_from_gens",
    "sympy.polys.numberfields.modules.Module.submodule_from_gens",
    "NFModule",
    &[
        pos("self", Ty::Any),
        pos("gens", Ty::Any),
        opt("hnf", Ty::Any, Lit::Bool(true)),
        opt("hnf_modulus", Ty::Any, Lit::None),
    ],
    Ty::Any,
    module_submodule_from_gens,
)
.borrow_objects();

fn module_submodule_from_gens(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let generators = a.value(1);
    let iterator = crate::object::iter::of(c, &generators)?;
    while let Some(g) = c.host.next_object(&iterator)? {
        if !equal(c, &get(c, &g, "module")?, &this)? {
            return Err(
                Error::InvalidArgument("Generators must belong to this module.".into()).into(),
            );
        }
    }
    let n = slot::len(c, &generators)?;
    if n == 0 {
        return Err(Error::InvalidArgument("Need at least one generator.".into()).into());
    }
    let first = slot::get_item(c, &generators, &Value::int(0))?;
    let rows = get(c, &first, "n")?;
    let denominator = if n == 1 {
        get(c, &slot::get_item(c, &generators, &Value::int(0))?, "denom")?
    } else {
        let iterator = crate::object::iter::of(c, &generators)?;
        let mut denominators = vec![];
        while let Some(g) = c.host.next_object(&iterator)? {
            denominators.push(get(c, &g, "denom")?);
        }
        helper(c, "ilcm", denominators)?
    };
    let zz = base::global_value(c, MODULE, "ZZ", Value::Domain(bela_polys::domain::Dom::ZZ))?;
    let empty = matrix_class(
        c,
        "zeros",
        vec![Value::Tuple(vec![rows, Value::int(0)]), zz],
    )?;
    let mut matrix = method_lazy(c, &empty, "hstack", || {
        let iterator = crate::object::iter::of(c, &generators)?;
        let mut cols = vec![];
        while let Some(g) = c.host.next_object(&iterator)? {
            let scale = crate::raw_ops::floor_divide(c, &denominator, &get(c, &g, "denom")?)?;
            cols.push(multiply(c, &scale, &get(c, &g, "col")?)?);
        }
        Ok(cols)
    })?;
    if c.host.truthy(&a.value(2))? {
        matrix = hnf(c, matrix, a.value(3))?;
    }
    method_kw(
        c,
        &this,
        "submodule_from_matrix",
        vec![matrix],
        vec![("denom".into(), denominator)],
    )
}

/// `submodule_from_matrix(self, B, denom=1)`
pub static MODULE_SUBMODULE_FROM_MATRIX: Op = Op::method(
    "NFModule.submodule_from_matrix",
    "sympy.polys.numberfields.modules.Module.submodule_from_matrix",
    "NFModule",
    &[
        pos("self", Ty::Any),
        pos("B", Ty::Any),
        opt("denom", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    module_submodule_from_matrix,
)
.borrow_objects();

fn module_submodule_from_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let matrix = a.value(1);
    let shape = get(c, &matrix, "shape")?;
    let mut shape = items(c, &shape)?.into_iter();
    let rows = shape.next().ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 0)".into())
    })?;
    let _cols = shape.next().ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 2, got 1)".into())
    })?;
    if shape.next().is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    if !c
        .host
        .truthy(&get(c, &get(c, &matrix, "domain")?, "is_ZZ")?)?
    {
        return Err(Error::InvalidArgument("Matrix must be over ZZ.".into()).into());
    }
    if !crate::object::compare::equal(c, &rows, &get(c, &this, "n")?)? {
        return Err(
            Error::InvalidArgument("Matrix row count must match base module.".into()).into(),
        );
    }
    construct(
        c,
        "Submodule",
        vec![this, matrix],
        vec![("denom".into(), a.value(2))],
    )
}

/// `whole_submodule(self)`
pub static MODULE_WHOLE_SUBMODULE: Op = Op::method(
    "NFModule.whole_submodule",
    "sympy.polys.numberfields.modules.Module.whole_submodule",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_whole_submodule,
)
.borrow_objects();

fn module_whole_submodule(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = get(c, &a.value(0), "n")?;
    let op = crate::find("DomainMatrix.eye")
        .ok_or_else(|| Error::Unsupported("DomainMatrix.eye".into()))?;
    let eye = c.host.call_operation(
        c,
        op,
        vec![
            Value::Class("DomainMatrix".into()),
            n,
            Value::Domain(bela_polys::domain::Dom::ZZ),
        ],
    )?;
    method(c, &a.value(0), "submodule_from_matrix", vec![eye])
}

/// `zero(self)`
pub static MODULE_ZERO: Op = Op::method(
    "NFModule.zero",
    "sympy.polys.numberfields.modules.Module.zero",
    "NFModule",
    &[pos("self", Ty::Any)],
    Ty::Any,
    module_zero,
)
.borrow_objects();

fn module_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let zero = c.host.call_object(&a.value(0), vec![Value::int(0)])?;
    multiply(c, &zero, &Value::int(0))
}

crate::register_ops! {
    MODULE_ANCESTORS,
    MODULE_BASIS_ELEMENTS,
    MODULE_ELEMENT_FROM_RATIONAL,
    MODULE_ENDOMORPHISM_RING,
    MODULE_IS_COMPAT_COL,
    MODULE_MULT_TAB,
    MODULE_NEAREST_COMMON_ANCESTOR,
    MODULE_ONE,
    MODULE_POWER_BASIS_ANCESTOR,
    MODULE_REPRESENT,
    MODULE_STARTS_WITH_UNITY,
    MODULE_SUBMODULE_FROM_GENS,
    MODULE_SUBMODULE_FROM_MATRIX,
    MODULE_WHOLE_SUBMODULE,
    MODULE_ZERO,
    MODULE_CALL,
}

/// `__call__(self, spec, denom=1)`
pub static MODULE_CALL: Op = Op::method(
    "NFModule.__call__",
    "sympy.polys.numberfields.modules.Module.__call__",
    "NFModule",
    &[
        pos("self", Ty::Any),
        pos("spec", Ty::Any),
        opt("denom", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    module_call,
)
.borrow_objects();

fn module_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut spec = a.value(1);
    let integer = if c.host.exports_containers() {
        c.host
            .instance_of(&spec, &Value::Class("builtins.int".into()))?
    } else {
        matches!(spec, Value::Int(_) | Value::Bool(_))
    };
    if integer
        && c.host.compare("<=", &Value::int(0), &spec)?
        && c.host.compare("<", &spec, &get(c, &this, "n")?)?
    {
        let eye = matrix_class(
            c,
            "eye",
            vec![
                get(c, &this, "n")?,
                Value::Domain(bela_polys::domain::Dom::ZZ),
            ],
        )?;
        spec = method(c, &column(c, &eye, spec)?, "to_dense", vec![])?;
    }
    if !c
        .host
        .truthy(&method(c, &this, "is_compat_col", vec![spec.clone()])?)?
    {
        return Err(Error::InvalidArgument("Compatible column vector required.".into()).into());
    }
    let op = &super::nf_module_helpers9::MAKE_MOD_ELT;
    base::call_global(
        c,
        MODULE,
        "make_mod_elt",
        vec![this, spec],
        vec![("denom".into(), a.value(2))],
        |c, mut args| {
            args.push(a.value(2));
            table_call(c, op, args, vec![])
        },
    )
}

fn n_property(_c: &Ctx<'_>, _v: &Value) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}
fn parent_property(_c: &Ctx<'_>, _v: &Value) -> Result<Value> {
    Ok(Value::None)
}
fn field_property(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(
        c,
        &method(c, v, "power_basis_ancestor", vec![])?,
        "number_field",
    )
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.Module",
    name: "Module",
    module: MODULE,
    properties: &[
        Property {
            name: "n",
            get: n_property,
            set: None,
        },
        Property {
            name: "parent",
            get: parent_property,
            set: None,
        },
        Property {
            name: "number_field",
            get: field_property,
            set: None,
        },
    ],
    methods: &[
        &MODULE_ANCESTORS,
        &MODULE_BASIS_ELEMENTS,
        &MODULE_ELEMENT_FROM_RATIONAL,
        &MODULE_ENDOMORPHISM_RING,
        &MODULE_IS_COMPAT_COL,
        &MODULE_MULT_TAB,
        &MODULE_NEAREST_COMMON_ANCESTOR,
        &MODULE_ONE,
        &MODULE_POWER_BASIS_ANCESTOR,
        &MODULE_REPRESENT,
        &MODULE_STARTS_WITH_UNITY,
        &MODULE_SUBMODULE_FROM_GENS,
        &MODULE_SUBMODULE_FROM_MATRIX,
        &MODULE_WHOLE_SUBMODULE,
        &MODULE_ZERO,
        &MODULE_CALL,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}

// Domain class metadata consumed by the Source column checks (A6.4).
static DOMAIN_FLAGS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "Domain",
    attrs: &[
        ("is_ZZ", |_, value| {
            Ok(Value::Bool(match &(value) {
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .is_some_and(|__n16_data| {
                            matches!(__n16_data, bela_polys::domain::Dom::ZZ)
                        }) =>
                {
                    let bela_polys::domain::Dom::ZZ = crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor")
                    else {
                        unreachable!("checked owner pattern")
                    };
                    true
                }
                _ => false,
            }))
        }),
        ("is_FF", |_, value| {
            Ok(Value::Bool(match &(value) {
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .is_some_and(|__n16_data| {
                            matches!(__n16_data, bela_polys::domain::Dom::FF(_))
                        }) =>
                {
                    let bela_polys::domain::Dom::FF(_) = crate::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor")
                    else {
                        unreachable!("checked owner pattern")
                    };
                    true
                }
                _ => false,
            }))
        }),
    ],
};

static POLY_GENERATOR: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "Poly",
    attrs: &[("gen", |c, value| {
        let gens = attr::get(c, value, "gens")?;
        slot::get_item(c, &gens, &Value::int(0))
    })],
};
crate::register_value_attrs! { DOMAIN_FLAGS, POLY_GENERATOR, }

pub fn negate(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(element) = crate::models::transport::elem(&(value))
    {
        return method(
            c,
            &Value::Domain(element.dom.clone()),
            "neg",
            vec![value.clone()],
        );
    }
    crate::raw_ops::negate(c, value)
}
