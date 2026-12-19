//! Shared caller-context conversion mechanics, extracted verbatim from CA1.
use bela_core::{Error, Expr};
use bela_native_base::object::{attr, iter, slot};
use bela_native_base::{Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;

pub fn get(c: &Ctx<'_>, o: &Value, name: &str) -> Result<Value> {
    attr::get(c, o, name)
}

pub fn item(c: &Ctx<'_>, o: &Value, i: usize) -> Result<Value> {
    slot::get_item(c, o, &Value::int_u64(i as u64))
}

pub fn module(c: &Ctx<'_>, module: &str, name: &'static str) -> Result<Value> {
    let native = if matches!(
        name,
        "Basic"
            | "ValueError"
            | "Product"
            | "Sum"
            | "MatrixBase"
            | "Matrix"
            | "Piecewise"
            | "ExprCondPair"
            | "RisingFactorial"
            | "CRootOf"
            | "PythonMPQ"
    ) {
        Value::Class(name.into())
    } else {
        Value::Builtin(name.into())
    };
    c.host.module_value(module, name, native)
}

pub fn instance(c: &Ctx<'_>, o: &Value, module_name: &str, name: &'static str) -> Result<bool> {
    let class = c
        .host
        .module_value(module_name, name, Value::Class(name.into()))?;
    c.host.instance_of(o, &class)
}

pub fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let iterator = iter::of(c, v)?;
    let mut out = Vec::new();
    while let Some(x) = c.host.next_item(&iterator)? {
        out.push(require(c, &x)?);
    }
    Ok(out)
}

pub fn require(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(e) = c.host.native_expression(v)? {
        return Ok(e);
    }
    if let Some((re, im)) = c.host.primitive_complex(v)? {
        let imaginary = c.core.mul([
            c.core.float(im),
            c.core.special(bela_core::Special::ImaginaryUnit),
        ])?;
        return Ok(c.core.add([c.core.float(re), imaginary])?);
    }
    let p = c.host.primitive_value(v)?.unwrap_or_else(|| v.clone());
    match p {
        Value::Expr(e) => Ok(e),
        Value::Int(i) => Ok(c.core.integer(i)),
        Value::Float(x) => Ok(c.core.float(x)),
        Value::Payload(ref __n16_payload_0)
            if bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_poly_values::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            c.sympify_expr(&p)
        }
        ref value if bela_native_matrix_support::get(value).is_some() => c.sympify_expr(value),
        Value::Payload(ref __n16_payload_0)
            if bela_native_poly_values::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some()
                && {
                    let ref e = bela_native_poly_values::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    matches!(e.dom, bela_polys::domain::Dom::QQ)
                } =>
        {
            let _ = bela_native_poly_values::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            c.sympify_expr(&p)
        }
        Value::Foreign(_) => {
            // Query the actual type, not isinstance(value, ...): the latter
            // could invoke an arbitrary object's __class__ property.
            let cls = c.host.class_of(v)?;
            if !c.host.subclass_of(&cls, &Value::Class("bool".into()))? {
                if c.host.subclass_of(&cls, &Value::Class("int".into()))? {
                    return Ok(c.core.integer(c.host.index_integer(v)?));
                }
                if c.host.subclass_of(&cls, &Value::Class("float".into()))? {
                    return Ok(c.core.float(c.host.float(v)?));
                }
                let mpq = module(c, "sympy.external.pythonmpq", "PythonMPQ")?;
                if c.host.subclass_of(&cls, &mpq)? {
                    return c.sympify_expr(v);
                }
            }
            Err(Error::Type(format!(
                "cannot convert {} to an sympy_bela expression",
                c.host.type_name(v)
            ))
            .into())
        }
        _ => Err(Error::Type(format!(
            "cannot convert {} to an sympy_bela expression",
            c.host.type_name(v)
        ))
        .into()),
    }
}

pub fn values(xs: impl IntoIterator<Item = Expr>) -> Value {
    Value::List(xs.into_iter().map(Value::Expr).collect())
}
