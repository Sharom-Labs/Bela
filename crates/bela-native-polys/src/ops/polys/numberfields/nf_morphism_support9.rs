//! Numberfield morphism bodies consume existing object and mathematical APIs.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, class, instance, slot};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
pub const MODULE: &str = "sympy.polys.numberfields.modules";
pub fn get(c: &Ctx<'_>, v: &Value, name: &str) -> Result<Value> {
    if !c.host.exports_containers() {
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

pub fn set(c: &Ctx<'_>, v: &Value, name: &str, x: Value) -> Result<()> {
    attr::set(c, v, name, x)
}

pub fn method(c: &Ctx<'_>, v: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    method_kw(c, v, name, args, vec![])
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
    if !c.host.exports_containers() {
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

pub fn none(c: &Ctx<'_>, v: &Value) -> bool {
    v.is_none() || c.host.same_object(v, &Value::None)
}

pub fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    crate::object::iter::items(c, v)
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
