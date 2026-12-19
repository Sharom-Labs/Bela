//! Source FracField builders, deferred until the coupled family switch.
use crate::object::{attr, base};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};

macro_rules! builder {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("FracField.", $name),
            concat!("sympy.polys.fields.FracField.", $name),
            "FracField",
            &[
                pos("self", Ty::Any),
                pos("numer", Ty::Any),
                opt("denom", Ty::Any, Lit::None),
            ],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
builder!(RAW_NEW, "raw_new", |c, a| {
    attr::call(c, &a.value(0), "dtype", vec![a.value(1), a.value(2)])
});
builder!(NEW, "new", |c, a| {
    let this = a.value(0);
    let numer = a.value(1);
    let mut denom = a.value(2);
    if c.host.same_object(&denom, &Value::None) {
        denom = attr::get(c, &attr::get(c, &this, "ring")?, "one")?;
    }
    let cancelled = attr::call(c, &numer, "cancel", vec![denom])?;
    let pair = super::slim_po3_monomials::unpack(c, &cancelled, 2)?;
    attr::call(c, &this, "raw_new", pair)
});

pub static DOMAIN_NEW: Op = Op::method(
    "FracField.domain_new",
    "sympy.polys.fields.FracField.domain_new",
    "FracField",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    |c, a| {
        attr::call(
            c,
            &attr::get(c, &a.value(0), "domain")?,
            "convert",
            vec![a.value(1)],
        )
    },
)
.borrow_objects();

pub static GROUND_NEW: Op = Op::method(
    "FracField.ground_new",
    "sympy.polys.fields.FracField.ground_new",
    "FracField",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    |c, a| ground(c, &a.value(0), a.value(1)),
)
.borrow_objects();

fn ground(c: &Ctx<'_>, this: &Value, element: Value) -> Result<Value> {
    let attempt = || {
        attr::call_lazy(c, this, "new", || {
            let ring = attr::get(c, this, "ring")?;
            let numer = attr::call(c, &ring, "ground_new", vec![element.clone()])?;
            Ok(vec![numer])
        })
    };
    match attempt() {
        Ok(value) => Ok(value),
        Err(error) => {
            let class = base::global_value(
                c,
                "sympy.polys.fields",
                "CoercionFailed",
                Value::Class("CoercionFailed".into()),
            )?;
            if !c.host.exception_matches(&error, &class)? {
                return Err(error);
            }
            let domain = attr::get(c, this, "domain")?;
            if c.host.truthy(&attr::get(c, &domain, "is_Field")?)?
                || !c.host.truthy(&attr::get(c, &domain, "has_assoc_Field")?)?
            {
                return Err(error);
            }
            let ring = attr::get(c, this, "ring")?;
            let field = attr::call(c, &domain, "get_field", vec![])?;
            let element = attr::call(c, &field, "convert", vec![element])?;
            let numer = attr::call_lazy(c, &ring, "ground_new", || {
                Ok(vec![attr::call(c, &field, "numer", vec![element.clone()])?])
            })?;
            let denom = attr::call_lazy(c, &ring, "ground_new", || {
                Ok(vec![attr::call(c, &field, "denom", vec![element])?])
            })?;
            attr::call(c, this, "raw_new", vec![numer, denom])
        }
    }
}


crate::register_ops! { RAW_NEW, NEW, DOMAIN_NEW, GROUND_NEW, }
