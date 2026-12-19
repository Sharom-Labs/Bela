//! Factors' public algebra over the existing engine kernels. Runtime records
//! transport only the owned factor dictionary and optional original identity.
use crate::{
    Ctx, Result, Value,
    op::{Op, Ty, pos},
    runtime_object::RuntimeObject,
};
use std::sync::Arc;
use bela_core::{Error, Factors, Number};
pub const CLASS: &str = "sympy.core.exprtools.Factors";

pub fn record(f: Factors) -> Value {
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: CLASS.into(),
        fields: vec![(
            "factors".into(),
            Value::Dict(
                f.0.into_iter()
                    .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                    .collect(),
            ),
        )],
        text: None,
        original: None,
    }))
}
fn snapshot(c: &Ctx<'_>, v: &Value) -> Result<Option<Factors>> {
    let Some(o) = c.host.object_snapshot(v, CLASS)? else {
        return Ok(None);
    };
    let fields = items(c, &o.attribute("factors")?)?;
    Ok(Some(Factors(
        fields
            .iter()
            .map(|(k, v)| {
                Ok((
                    c.core.import(&c.sympify_expr(k)?)?,
                    c.core.import(&c.sympify_expr(v)?)?,
                ))
            })
            .collect::<Result<_>>()?,
    )))
}
fn factors(c: &Ctx<'_>, v: &Value) -> Result<(Factors, bool)> {
    if let Some(f) = snapshot(c, v)? {
        return Ok((f, false));
    }
    if matches!(v, Value::None) {
        return Ok((Factors::default(), true));
    }
    if matches!(
        v,
        Value::Int(_) | Value::Float(_) | Value::Expr(_) | Value::Bool(_)
    ) {
        return Ok((c.core.factors_of(&c.sympify_expr(v)?)?, true));
    }
    let entries = items(c, v)?;
    let f = Factors(
        entries
            .iter()
            .map(|(k, v)| {
                Ok((
                    c.core.import(&c.sympify_expr(k)?)?,
                    c.core.import(&c.sympify_expr(v)?)?,
                ))
            })
            .collect::<Result<_>>()?,
    );
    Ok((c.core.factors_from_dict(f)?, true))
}
fn run(c: &Ctx<'_>, s: &Value, o: &Value, method: &str) -> Result<Value> {
    let f = snapshot(c, s)?.ok_or_else(|| Error::Type("expected Factors".into()))?;
    if method == "as_expr" {
        return Ok(Value::Expr(c.core.factors_as_expr(&f)));
    }
    if method == "pow" {
        let o = if let Some(g) = snapshot(c, o)? {
            let e = c.core.factors_as_expr(&g);
            if let Some(n) = e.as_number().and_then(Number::as_integer) {
                Value::Int(n.clone())
            } else {
                Value::Expr(e)
            }
        } else {
            o.clone()
        };
        if let Value::Bool(b) = &o {
            return Ok(record(
                c.core
                    .factors_pow(&f, &bela_core::Integer::from(i64::from(*b)))?,
            ));
        }
        if let Value::Int(n) = &o {
            if !n.is_negative() {
                return Ok(record(c.core.factors_pow(&f, n)?));
            }
        }
        return Err(Error::InvalidArgument(format!(
            "expected non-negative integer, got {}",
            c.host.to_str(&o)?
        ))
        .into());
    }
    let (g, given) = factors(c, o)?;
    let zero = || c.core.factors_of(&c.core.zero());
    match method {
        "mul" => Ok(record(c.core.factors_mul(&f, &g)?)),
        "gcd" => {
            if given && g.is_zero() {
                Ok(s.clone())
            } else {
                Ok(record(c.core.factors_gcd(&f, &g)?))
            }
        }
        "lcm" => Ok(record(if given && (g.is_zero() || f.is_zero()) {
            zero()?
        } else {
            c.core.factors_lcm(&f, &g)?
        })),
        _ => {
            let (a, b) = if given && g.is_zero() {
                if method != "normal" {
                    return Err(Error::ZeroDivision(String::new()).into());
                }
                (Factors::default(), zero()?)
            } else if given && f.is_zero() {
                (zero()?, Factors::default())
            } else if method == "normal" {
                c.core.factors_normal(&f, &g)?
            } else {
                c.core.factors_div(&f, &g)?
            };
            Ok(match method {
                "quo" => record(a),
                "rem" => record(b),
                _ => Value::Tuple(vec![record(a), record(b)]),
            })
        }
    }
}
macro_rules! binary {
    ($id:ident,$name:literal) => {
        pub static $id: Op = Op::method(
            concat!("Factors.", $name),
            concat!("sympy.core.exprtools.Factors.", $name),
            "Factors",
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            Ty::Any,
            |c, a| run(c, &a.value(0), &a.value(1), $name),
        );
    };
}
binary!(MUL, "mul");
binary!(NORMAL, "normal");
binary!(DIV, "div");
binary!(QUO, "quo");
binary!(REM, "rem");
binary!(POW, "pow");
binary!(GCD, "gcd");
binary!(LCM, "lcm");
pub static AS_EXPR: Op = Op::method(
    "Factors.as_expr",
    "sympy.core.exprtools.Factors.as_expr",
    "Factors",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| run(c, &a.value(0), &Value::None, "as_expr"),
);

fn sequence(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs.clone()),
        _ => c.host.iter_items(v, false)?.ok_or_else(|| {
            Error::Type(format!("'{}' object is not iterable", c.host.type_name(v))).into()
        }),
    }
}
fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Value, Value)>> {
    if let Value::Dict(d) = v {
        return Ok(d.clone());
    }
    let source = (|| {
        let f = c.host.get_method(v, "items")?;
        c.host.call_kw(&f, vec![], vec![])
    })();
    let source = source.map_err(|_| Error::Type("expecting Expr or dictionary".into()))?;
    let mut pairs = Vec::new();
    for item in sequence(c, &source)? {
        let row = sequence(c, &item)?;
        if row.len() != 2 {
            return Err(Error::InvalidArgument(if row.len() < 2 {
                format!(
                    "not enough values to unpack (expected 2, got {})",
                    row.len()
                )
            } else {
                "too many values to unpack (expected 2)".into()
            })
            .into());
        }
        pairs.push((row[0].clone(), row[1].clone()));
    }
    Ok(pairs)
}
pub fn repr(o: &RuntimeObject) -> Result<String> {
    let core = bela_core::Context::new();
    let Value::Dict(d) = o.attribute("factors")? else {
        return Err(Error::Type("invalid Factors payload".into()).into());
    };
    let mut ts = d
        .iter()
        .map(|(k, v)| {
            Ok(core.tuple(&[
                core.import(&crate::Host::convert(&crate::NativeHost, &core, k)?)?,
                core.import(&crate::Host::convert(&crate::NativeHost, &core, v)?)?,
            ])?)
        })
        .collect::<Result<Vec<_>>>()?;
    bela_core::order::ordered(&mut ts);
    let mut ss = Vec::new();
    for t in ts {
        let args = bela_core::order::sympy_args(&t);
        ss.push(format!("{}: {}", args[0], args[1]));
    }
    Ok(format!("Factors({{{}}})", ss.join(", ")))
}
