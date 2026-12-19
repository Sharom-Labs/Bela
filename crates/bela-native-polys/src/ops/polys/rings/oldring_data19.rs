//! Shared-table operations of `sympy.polys.domains.old_polynomialring` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::NativeError;
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, value::ValueAttrs};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::domain::Dom;

/// `factorial(self, a)`
pub static POLYNOMIALRINGBASE_FACTORIAL: Op = Op::method(
    "PolynomialRingBase.factorial",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase.factorial",
    "PolynomialRingBase",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    polynomialringbase_factorial,
)
.borrow_objects();

pub fn polynomialringbase_factorial(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    factorial(c, a)
}

/// `frac_field(self, *gens)`
pub static POLYNOMIALRINGBASE_FRAC_FIELD: Op = Op::method(
    "PolynomialRingBase.frac_field",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase.frac_field",
    "PolynomialRingBase",
    &[pos("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    polynomialringbase_frac_field,
)
.borrow_objects();

pub fn polynomialringbase_frac_field(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    nested(c, a)
}

/// `new(self, element)`
pub static POLYNOMIALRINGBASE_NEW: Op = Op::method(
    "PolynomialRingBase.new",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase.new",
    "PolynomialRingBase",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    polynomialringbase_new,
)
.borrow_objects();

pub fn polynomialringbase_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    construct_element(c, a, "sympy.polys.domains.old_polynomialring")
}

/// `poly_ring(self, *gens)`
pub static POLYNOMIALRINGBASE_POLY_RING: Op = Op::method(
    "PolynomialRingBase.poly_ring",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase.poly_ring",
    "PolynomialRingBase",
    &[pos("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    polynomialringbase_poly_ring,
)
.borrow_objects();

pub fn polynomialringbase_poly_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    nested(c, a)
}

crate::register_ops! {
    POLYNOMIALRINGBASE_GROUND_NEW,
    POLYNOMIALRINGBASE_FACTORIAL,
    POLYNOMIALRINGBASE_FRAC_FIELD,
    POLYNOMIALRINGBASE_NEW,
    POLYNOMIALRINGBASE_POLY_RING,
    GLOBALPOLYNOMIALRING_NEW,
    FRACTIONFIELD_FACTORIAL,
    FRACTIONFIELD_FRAC_FIELD,
    FRACTIONFIELD_NEW,
    FRACTIONFIELD_POLY_RING,
    DMP_DUNDER_NEW,
}

/// `new(self, element)`
pub static GLOBALPOLYNOMIALRING_NEW: Op = Op::method(
    "GlobalPolynomialRing.new",
    "sympy.polys.domains.old_polynomialring.GlobalPolynomialRing.new",
    "GlobalPolynomialRing",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    globalpolynomialring_new,
)
.borrow_objects();

pub fn globalpolynomialring_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let element = a.value(1);
    let mut dictionary = base::global_value(c, OLD_POLY, "dict", Value::Builtin("dict"))?;
    if matches!(dictionary, Value::Builtin("dict")) {
        dictionary = Value::Class("dict".into());
    }
    if c.host.instance_of(&element, &dictionary)? {
        let constructor = base::global_value(c, OLD_POLY, "DMP", Value::Class("DMP".into()))?;
        return attr::call_lazy(c, &constructor, "from_dict", || {
            Ok(vec![
                element,
                level(c, &owner, OLD_POLY)?,
                attr::get(c, &owner, "dom")?,
            ])
        });
    }
    let domain = attr::get(c, &owner, "dom")?;
    let contained = if match &(domain) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    } {
        if crate::elements::not_a_coeff(c, &element) {
            false
        } else {
            match attr::call(c, &domain, "convert", vec![element.clone()]) {
                Ok(_) => true,
                Err(e) if crate::exception_class(&e) == Some("CoercionFailed") => false,
                Err(e) => return Err(e),
            }
        }
    } else {
        c.host.contains_object(&domain, &element)?
    };
    if contained {
        return attr::call_lazy(c, &owner, "_ground_new", || {
            Ok(vec![attr::call(c, &domain, "convert", vec![element])?])
        });
    }
    construct_element(c, a, OLD_POLY)
}

/// `factorial(self, a)`
pub static FRACTIONFIELD_FACTORIAL: Op = Op::method(
    "OldFractionField.factorial",
    "sympy.polys.domains.old_fractionfield.FractionField.factorial",
    "OldFractionField",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    fractionfield_factorial,
)
.borrow_objects();

pub fn fractionfield_factorial(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    factorial(c, a)
}

/// `frac_field(self, *gens)`
pub static FRACTIONFIELD_FRAC_FIELD: Op = Op::method(
    "OldFractionField.frac_field",
    "sympy.polys.domains.old_fractionfield.FractionField.frac_field",
    "OldFractionField",
    &[pos("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    fractionfield_frac_field,
)
.borrow_objects();

pub fn fractionfield_frac_field(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    nested(c, a)
}

/// `new(self, element)`
pub static FRACTIONFIELD_NEW: Op = Op::method(
    "OldFractionField.new",
    "sympy.polys.domains.old_fractionfield.FractionField.new",
    "OldFractionField",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    fractionfield_new,
)
.borrow_objects();

pub fn fractionfield_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    construct_element(c, a, "sympy.polys.domains.old_fractionfield")
}

/// `poly_ring(self, *gens)`
pub static FRACTIONFIELD_POLY_RING: Op = Op::method(
    "OldFractionField.poly_ring",
    "sympy.polys.domains.old_fractionfield.FractionField.poly_ring",
    "OldFractionField",
    &[pos("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    fractionfield_poly_ring,
)
.borrow_objects();

pub fn fractionfield_poly_ring(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    nested(c, a)
}

pub const OLD_POLY: &str = "sympy.polys.domains.old_polynomialring";
pub fn nested(c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(NativeError::raised(
        c,
        "builtins",
        "NotImplementedError",
        vec![Value::str("nested domains not allowed")],
    ))
}
pub fn level(c: &Ctx<'_>, owner: &Value, module: &str) -> Result<Value> {
    let len = base::global_value(c, module, "len", Value::Builtin("len"))?;
    let gens = attr::get(c, owner, "gens")?;
    let size = if matches!(len, Value::Builtin("len")) {
        Value::Int(num_bigint::BigInt::from(c.host.len_object(&gens)?).into())
    } else {
        base::construct(c, &len, vec![gens], vec![])?
    };
    crate::raw_ops::binary(c, crate::Arith::Sub, &size, &Value::int(1))
}
pub fn construct_element(c: &Ctx<'_>, a: &Args, module: &str) -> Result<Value> {
    let owner = a.value(0);
    let constructor = attr::get(c, &owner, "dtype")?;
    let domain = attr::get(c, &owner, "dom")?;
    let level = level(c, &owner, module)?;
    base::construct(c, &constructor, vec![a.value(1), domain, level], vec![])
}
pub fn factorial(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let constructor = attr::get(c, &owner, "dtype")?;
    let coefficient = attr::call(
        c,
        &attr::get(c, &owner, "dom")?,
        "factorial",
        vec![a.value(1)],
    )?;
    base::construct(c, &constructor, vec![coefficient], vec![])
}

/// Private helper needed by GlobalPolynomialRing.new's ground branch.
pub static POLYNOMIALRINGBASE_GROUND_NEW: Op = Op::method(
    "PolynomialRingBase._ground_new",
    "sympy.polys.domains.old_polynomialring.PolynomialRingBase._ground_new",
    "PolynomialRingBase",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    |c, a| {
        let owner = a.value(0);
        let one = if match &(owner) {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        } {
            // Native old-domain constants are coefficient carriers. Reify the
            // same canonical DMP value through its existing shared constructor.
            let class = Value::Class("DMP".into());
            attr::call(
                c,
                &class,
                "one",
                vec![level(c, &owner, OLD_POLY)?, attr::get(c, &owner, "dom")?],
            )?
        } else {
            attr::get(c, &owner, "one")?
        };
        attr::call(c, &one, "ground_new", vec![a.value(1)])
    },
)
.borrow_objects();

// Immutable metadata projection for C; runtime calls read the actual field.
pub fn ground(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    if let Some(Dom::Agca(ring)) = crate::models::transport::domain(&(owner)) {
        return Ok(Value::Domain(ring.ground_dom().clone()));
    }
    Err(Error::Attribute(format!(
        "'{}' object has no attribute 'dom'",
        c.host.type_name(owner)
    ))
    .into())
}
pub static ATTRS: ValueAttrs = ValueAttrs {
    class: "Domain",
    attrs: &[("dom", ground)],
};
crate::register_value_attrs! { ATTRS, }

/// `__new__(cls, rep, dom, lev=None)`
pub static DMP_DUNDER_NEW: Op = Op::method(
    "DMP.__new__",
    "sympy.polys.polyclasses.DMP.__new__",
    "DMP",
    &[
        pos("cls", Ty::Any),
        pos("rep", Ty::Any),
        pos("dom", Ty::Any),
        opt("lev", Ty::Any, Lit::None),
    ],
    Ty::Any,
    dmp_dunder_new,
)
.staticmethod()
.borrow_objects();

pub fn dmp_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let mut rep = a.value(1);
    let mut lev = a.value(3);
    if lev.is_none() || c.host.same_object(&lev, &Value::None) {
        let result = base::call_helper(
            c,
            "sympy.polys.polyclasses",
            "dmp_validate",
            vec![rep],
            |c, args| {
                let op = &super::dense::basic::DMP_VALIDATE;
                let args = args
                    .into_iter()
                    .map(|arg| dense_input(c, arg, 0))
                    .collect::<Result<Vec<_>>>()?;
                op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
            },
        )?;
        [rep, lev] = super::ddm_object10::unpack_shape(c, &result)?;
    } else if !c.host.instance_of(&rep, &Value::Class("list".into()))? {
        return Err(NativeError::raised(
            c,
            "sympy.polys.polyerrors",
            "CoercionFailed",
            vec![Value::str(&format!(
                "expected list, got {}",
                if c.host.exports_containers() {
                    c.host.repr(&base::type_of(c, &rep)?)?
                } else {
                    format!("<class '{}'>", c.host.type_name(&rep))
                }
            ))],
        ));
    }
    attr::call(c, &cls, "new", vec![rep, a.value(2), lev])
}

// The legacy validator consumes builtin-shaped dense data. Preserve foreign
// scalar coefficients, but project list containers (including subclasses)
// through the ordinary iterable codec, recursively for multivariate input.
pub fn dense_input(c: &Ctx<'_>, value: Value, depth: usize) -> Result<Value> {
    if depth >= 256 {
        return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
    }
    let projected = c.host.primitive_value(&value)?.unwrap_or(value);
    let projected = crate::object::argument::adapt(c, projected)?;
    let items = if let Value::List(items) = projected {
        items
    } else if c
        .host
        .instance_of(&projected, &Value::Class("list".into()))?
    {
        crate::object::iter::items(c, &projected)?
    } else {
        return Ok(projected);
    };
    items
        .into_iter()
        .map(|item| dense_input(c, item, depth + 1))
        .collect::<Result<Vec<_>>>()
        .map(Value::List)
}
