//! Shared monomial objects, including mutable slots and retained constructors.
use crate::{
    Args, Ctx, Op, Result, Ty, Value,
    class_identity::{Class, Identity},
    op::{Lit, opt, pos, varargs},
    shared::Shared,
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
#[derive(Clone)]
pub struct Object {
    pub exponents: Value,
    pub gens: Value,
    pub class: Option<Class>,
    pub native_constructor: bool,
    pub rebuild_hook: Option<std::sync::Arc<dyn crate::class_identity::CallerConstructor>>,
    pub rebuild_hook_origin: Option<Value>,
}
pub type State = Shared<Object>;
pub fn object(value: Object) -> Value {
    Value::Shared(
        Shared::with_protocols(
            "Monomial",
            &crate::runtime::shared_protocols::MONOMIAL,
            value,
        )
        .object(),
    )
}
pub fn receiver(c: &Ctx<'_>, value: &Value) -> Result<State> {
    c.host
        .shared_object(value)?
        .and_then(|v| v.typed::<Object>())
        .ok_or_else(|| Error::Type("expected a Monomial".into()).into())
}
pub fn snapshot(state: &State) -> Result<Object> {
    Ok(state
        .lock()
        .map_err(|_| Error::Runtime("monomial state poisoned".into()))?
        .clone())
}
pub fn projected(v: &Value) -> Result<Value> {
    // Caller containers are live metadata views. Do not cache a derived
    // strong graph: a caller list can point back to its monomial.
    if let Value::Shared(object) = v
        && let Some(state) = object.typed::<crate::owned_data::Container>()
    {
        if let Some(origin) = crate::owned_data::origin(&state)? {
            return origin.read();
        }
    }
    crate::owned_data::projection(v)
}
pub fn sequence(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let v = projected(v)?;
    match v {
        Value::List(v) | Value::Tuple(v) => Ok(v),
        v => c.host.iter_items(&v, false)?.ok_or_else(|| {
            Error::Type(format!("'{}' object is not iterable", c.host.type_name(&v))).into()
        }),
    }
}
pub fn truth(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    c.host.truthy(&projected(v)?)
}
pub static NEW: Op = Op::function(
    "_monomial_new",
    "sympy_bela._runtime.monomial_new",
    &[pos("monom", Ty::Any), opt("gens", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let parsed = super::monomial_state::construct(c, projected(&a.value(0))?, a.value(1))?;
        let parsed = super::monomial_state::snapshot(&parsed)?;
        Ok(object(Object {
            exponents: crate::owned_data::own(parsed.exponent_value())?,
            gens: parsed.generators,
            class: None,
            native_constructor: true,
            rebuild_hook: None,
            rebuild_hook_origin: None,
        }))
    },
);
pub fn construct(
    c: &Ctx<'_>,
    class: &Class,
    args: &[Value],
    kwargs: &crate::class_identity::Keywords,
) -> Result<Value> {
    let args = crate::bind(&NEW, args.to_vec(), kwargs.to_vec())?;
    let value = NEW.run(c, &args)?;
    receiver(c, &value)?
        .lock()
        .map_err(|_| Error::Runtime("monomial state poisoned".into()))?
        .class = Some(class.clone());
    Ok(value)
}
pub fn computed_rebuild(c: &Ctx<'_>, o: &Object, exponents: Value) -> Result<Value> {
    if let Some(hook) = &o.rebuild_hook {
        return hook.call(c, &[exponents], &[]);
    }
    if o.native_constructor
        && matches!(&exponents,Value::Tuple(values) if values.iter().all(|v|matches!(v,Value::Int(_))))
    {
        let mut result = o.clone();
        result.exponents = crate::owned_data::own(exponents)?;
        return Ok(object(result));
    }
    rebuild(c, o, exponents, Value::None)
}
pub fn rebuild(c: &Ctx<'_>, o: &Object, exponents: Value, gens: Value) -> Result<Value> {
    let gens = if truth(c, &gens)? {
        gens
    } else {
        o.gens.clone()
    };
    if let Some(class) = &o.class {
        return Identity::construct(class, c, &[exponents, gens], &[]);
    }
    let args = crate::bind(&NEW, vec![exponents, gens], Vec::<(String, Value)>::new())?;
    NEW.run(c, &args)
}
macro_rules! method{($id:ident,$name:literal,[$($arg:expr),*],$body:expr)=>{pub static $id:Op=Op::method(concat!("Monomial.",$name),concat!("sympy.polys.monomials.Monomial.",$name),"Monomial",&[pos("self",Ty::Any),$($arg),*],Ty::Any,$body);};}
method!(
    REBUILD,
    "rebuild",
    [pos("exponents", Ty::Any), opt("gens", Ty::Any, Lit::None)],
    |c, a| {
        let o = snapshot(&receiver(c, &a.value(0))?)?;
        rebuild(c, &o, a.value(1), a.value(2))
    }
);
method!(AS_EXPR, "as_expr", [varargs("gens", Ty::Any)], |c, a| {
    let o = snapshot(&receiver(c, &a.value(0))?)?;
    let gens = if a.varargs.is_empty() {
        o.gens.clone()
    } else {
        Value::Tuple(a.varargs.clone())
    };
    if !truth(c, &gens)? {
        return Err(Error::InvalidArgument(format!(
            "Cannot convert {} to an expression without generators",
            display(c, &o)?
        ))
        .into());
    }
    let factors = sequence(c, &gens)?
        .into_iter()
        .zip(sequence(c, &o.exponents)?)
        .map(|(g, e)| Ok(c.core.pow(&c.convert(&g)?, &c.convert(&e)?)?))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.mul(factors)?))
});
pub fn other(c: &Ctx<'_>, value: &Value) -> Result<Option<Vec<Value>>> {
    if let Ok(state) = receiver(c, value) {
        return Ok(Some(sequence(c, &snapshot(&state)?.exponents)?));
    }
    if matches!(value, Value::Tuple(_))
        || matches!(value,Value::Expr(e) if matches!(e.node(),bela_core::Node::Compound(bela_core::Compound::Tuple,_)))
    {
        return sequence(c, value).map(Some);
    }
    Ok(None)
}
pub fn less(c: &Ctx<'_>, x: &Value, y: &Value) -> Result<bool> {
    if let (Value::Int(x), Value::Int(y)) = (x, y) {
        return Ok(x < y);
    }
    c.host.lt(&c.convert(x)?, &c.convert(y)?)
}
pub fn binary(c: &Ctx<'_>, a: &Args, kind: u8) -> Result<Value> {
    let o = snapshot(&receiver(c, &a.value(0))?)?;
    let Some(right) = other(c, &a.value(1))? else {
        return Err(if kind < 2 {
            Error::Type(format!(
                "an instance of Monomial class expected, got {}",
                c.host.to_str(&a.value(1))?
            ))
        } else {
            Error::NotImplemented(String::new())
        }
        .into());
    };
    let left = sequence(c, &o.exponents)?;
    let mut result = vec![];
    for (x, y) in left.into_iter().zip(right) {
        result.push(match kind {
            0 => {
                if less(c, &y, &x)? {
                    y
                } else {
                    x
                }
            }
            1 => {
                if less(c, &x, &y)? {
                    y
                } else {
                    x
                }
            }
            2 => super::elements::operators::binary(
                c,
                super::elements::operators::Arith::Add,
                &x,
                &y,
            )?,
            _ => super::elements::operators::binary(
                c,
                super::elements::operators::Arith::Sub,
                &x,
                &y,
            )?,
        });
    }
    if kind == 3 {
        for value in &result {
            if c.host.lt(&c.convert(value)?, &c.core.zero())? {
                let right = super::monomial_state::construct(
                    c,
                    Value::Tuple(other(c, &a.value(1))?.expect("monomial operand")),
                    Value::None,
                )?;
                let right = super::monomial_state::snapshot(&right)?;
                return Err(Error::Polynomial(format!(
                    "ExactQuotientFailed: {} does not divide {}",
                    right.display(c)?,
                    display(c, &o)?
                ))
                .into());
            }
        }
    }
    computed_rebuild(c, &o, Value::Tuple(result))
}
method!(GCD, "gcd", [pos("other", Ty::Any)], |c, a| binary(c, a, 0));
method!(LCM, "lcm", [pos("other", Ty::Any)], |c, a| binary(c, a, 1));
method!(MUL, "__mul__", [pos("other", Ty::Any)], |c, a| binary(
    c, a, 2
));
method!(DIV, "__truediv__", [pos("other", Ty::Any)], |c, a| binary(
    c, a, 3
));
method!(FLOORDIV, "__floordiv__", [pos("other", Ty::Any)], |c, a| {
    binary(c, a, 3)
});
method!(POW, "__pow__", [pos("other", Ty::Any)], |c, a| {
    let o = snapshot(&receiver(c, &a.value(0))?)?;
    let n = c.host.int(&a.value(1))?;
    if n < 0.into() {
        return Err(Error::InvalidArgument(format!(
            "a non-negative integer expected, got {}",
            c.host.to_str(&a.value(1))?
        ))
        .into());
    }
    let values = sequence(c, &o.exponents)?
        .into_iter()
        .map(|v| {
            super::elements::operators::binary(
                c,
                super::elements::operators::Arith::Mul,
                &v,
                &Value::Int(n.clone()),
            )
        })
        .collect::<Result<Vec<_>>>()?;
    computed_rebuild(c, &o, Value::Tuple(values))
});
pub fn display(c: &Ctx<'_>, o: &Object) -> Result<String> {
    let _guard = ProtocolGuard::enter()?;
    if truth(c, &o.gens)? {
        return sequence(c, &o.gens)?
            .into_iter()
            .zip(sequence(c, &o.exponents)?)
            .map(|(g, e)| Ok(format!("{}**{}", c.host.to_str(&g)?, c.host.to_str(&e)?)))
            .collect::<Result<Vec<_>>>()
            .map(|v| v.join("*"));
    }
    let name = match &o.class {
        Some(class) => class.info()?.name.to_string(),
        None => "Monomial".into(),
    };
    Ok(format!("{name}({})", projected(&o.exponents)?.py_repr()?))
}
method!(EQ, "__eq__", [pos("other", Ty::Any)], |c, a| {
    let o = snapshot(&receiver(c, &a.value(0))?)?;
    let value = if let Ok(other) = receiver(c, &a.value(1)) {
        projected(&snapshot(&other)?.exponents)?
    } else if other(c, &a.value(1))?.is_some() {
        a.value(1)
    } else {
        return Ok(Value::Bool(false));
    };
    fn tuple(v: Value) -> Value {
        match v {
            Value::Expr(e)
                if matches!(
                    e.node(),
                    bela_core::Node::Compound(bela_core::Compound::Tuple, _)
                ) =>
            {
                Value::Tuple(
                    e.args()
                        .iter()
                        .cloned()
                        .map(Value::Expr)
                        .map(tuple)
                        .collect(),
                )
            }
            Value::Tuple(values) => Value::Tuple(values.into_iter().map(tuple).collect()),
            v => v,
        }
    }
    Ok(Value::Bool(
        c.host.eq(&tuple(projected(&o.exponents)?), &tuple(value))?,
    ))
});
method!(NE, "__ne__", [pos("other", Ty::Any)], |c, a| {
    let Value::Bool(equal) = EQ.run(c, a)? else {
        unreachable!()
    };
    Ok(Value::Bool(!equal))
});
pub static GET: Op = Op::function(
    "_monomial_get",
    "sympy_bela._runtime.monomial_get",
    &[pos("monomial", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |c, a| {
        let o = snapshot(&receiver(c, &a.value(0))?)?;
        match c.host.to_str(&a.value(1))?.as_str() {
            "exponents" => Ok(o.exponents),
            "gens" => Ok(o.gens),
            name => Err(Error::Attribute(name.into()).into()),
        }
    },
);
pub static SET: Op = Op::function(
    "_monomial_set",
    "sympy_bela._runtime.monomial_set",
    &[
        pos("monomial", Ty::Any),
        pos("name", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let state = receiver(c, &a.value(0))?;
        let name = c.host.to_str(&a.value(1))?;
        let value = crate::owned_data::own(a.value(2))?;
        let old = {
            let mut o = state
                .lock()
                .map_err(|_| Error::Runtime("monomial state poisoned".into()))?;
            match name.as_str() {
                "exponents" => std::mem::replace(&mut o.exponents, value),
                "gens" => std::mem::replace(&mut o.gens, value),
                _ => return Err(Error::Attribute(name).into()),
            }
        };
        drop(old);
        Ok(Value::None)
    },
);
pub static RESTORE: Op = Op::function(
    "_monomial_restore",
    "sympy_bela._runtime.monomial_restore",
    &[pos("exponents", Ty::Any), pos("gens", Ty::Any)],
    Ty::Any,
    |_, a| {
        Ok(object(Object {
            exponents: crate::owned_data::own(a.value(0))?,
            gens: crate::owned_data::own(a.value(1))?,
            class: None,
            native_constructor: true,
            rebuild_hook: None,
            rebuild_hook_origin: None,
        }))
    },
);
/// Container protocol used by constructors and generic native consumers.
pub fn exponent_sequence(object: &crate::shared::SharedObject) -> Result<Option<Value>> {
    object
        .typed::<Object>()
        .map(|state| projected(&snapshot(&state)?.exponents))
        .transpose()
}
thread_local! {static DEPTH:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
pub struct ProtocolGuard;
impl ProtocolGuard {
    pub fn enter() -> Result<Self> {
        DEPTH.with(|depth| {
            if depth.get() >= 64 {
                return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
            }
            depth.set(depth.get() + 1);
            Ok(Self)
        })
    }
}
impl Drop for ProtocolGuard {
    fn drop(&mut self) {
        DEPTH.with(|depth| depth.set(depth.get() - 1));
    }
}
