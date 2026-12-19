//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_module9::{MODULE, get, is_class, method, none, set};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `compute_mult_tab(self)`
pub static POWERBASIS_COMPUTE_MULT_TAB: Op = Op::method(
    "PowerBasis.compute_mult_tab",
    "sympy.polys.numberfields.modules.PowerBasis.compute_mult_tab",
    "PowerBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasis_compute_mult_tab,
)
.borrow_objects();

fn powerbasis_compute_mult_tab(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let powers = crate::object::base::call_global(
        c,
        MODULE,
        "AlgIntPowers",
        vec![get(c, &this, "T")?],
        vec![],
        |c, args| {
            crate::object::base::construct(
                c,
                &Value::ClassIdentity(super::nf_algint_powers9::CLASS.identity()),
                args,
                vec![],
            )
        },
    )?;
    let table = Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
    let n = get(c, &this, "n")?;
    let index = |v: &Value| -> Result<i64> {
        c.host.index_integer(v)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
        })
    };
    for u in 0..index(&n)? {
        let row =
            Value::Shared(crate::object::dict::new(crate::object::dict::Flavor::Dict).object());
        crate::object::slot::set_item(c, &table, Value::int(u), row)?;
        for v in u..index(&n)? {
            let value = crate::object::slot::get_item(c, &powers, &Value::int(u + v))?;
            let row = crate::object::slot::get_item(c, &table, &Value::int(u))?;
            crate::object::slot::set_item(c, &row, Value::int(v), value)?;
        }
    }
    set(c, &this, "_mult_tab", table)?;
    Ok(Value::None)
}

/// `element_from_ANP(self, a)`
pub static POWERBASIS_ELEMENT_FROM_ANP: Op = Op::method(
    "PowerBasis.element_from_ANP",
    "sympy.polys.numberfields.modules.PowerBasis.element_from_ANP",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    powerbasis_element_from_anp,
)
.borrow_objects();

fn powerbasis_element_from_anp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    crate::object::attr::call_lazy(c, &a.value(0), "_element_from_rep_and_mod", || {
        Ok(vec![
            method(c, &other, "to_list", vec![])?,
            method(c, &other, "mod_to_list", vec![])?,
        ])
    })
}

/// `element_from_alg_num(self, a)`
pub static POWERBASIS_ELEMENT_FROM_ALG_NUM: Op = Op::method(
    "PowerBasis.element_from_alg_num",
    "sympy.polys.numberfields.modules.PowerBasis.element_from_alg_num",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    powerbasis_element_from_alg_num,
)
.borrow_objects();

fn powerbasis_element_from_alg_num(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    crate::object::attr::call_lazy(c, &a.value(0), "_element_from_rep_and_mod", || {
        Ok(vec![
            method(c, &get(c, &other, "rep")?, "to_list", vec![])?,
            method(
                c,
                &get(c, &get(c, &other, "minpoly")?, "rep")?,
                "to_list",
                vec![],
            )?,
        ])
    })
}

/// `element_from_poly(self, f)`
pub static POWERBASIS_ELEMENT_FROM_POLY: Op = Op::method(
    "PowerBasis.element_from_poly",
    "sympy.polys.numberfields.modules.PowerBasis.element_from_poly",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    powerbasis_element_from_poly,
)
.borrow_objects();

fn powerbasis_element_from_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut f = a.value(1);
    let n = get(c, &this, "n")?;
    let k = method(c, &f, "degree", vec![])?;
    if c.host.compare(">=", &k, &n)? {
        let modulus = get(c, &this, "T")?;
        f = if !c.host.exports_containers() && c.poly_of(&f)?.is_some() {
            method(c, &f, "rem", vec![modulus])?
        } else {
            crate::raw_ops::remainder(c, &f, &modulus)?
        };
    }
    if super::nf_module9::equal(c, &f, &Value::int(0))? {
        return method(c, &this, "zero", vec![]);
    }
    let rep = method(c, &get(c, &f, "rep")?, "to_list", vec![])?;
    let qq = crate::object::base::global_value(
        c,
        MODULE,
        "QQ",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )?;
    let cleared = super::nf_module9::helper_kw(
        c,
        "dup_clear_denoms",
        vec![rep, qq],
        vec![("convert".into(), Value::Bool(true))],
    )?;
    let pair = super::nf_module9::items(c, &cleared)?;
    let denominator = pair[0].clone();
    let reversed = crate::object::iter::reversed(c, &pair[1])?;
    let mut coefficients = super::nf_module9::items(c, &reversed)?;
    let ell = coefficients.len();
    let count = crate::raw_ops::binary(c, crate::Arith::Sub, &n, &Value::int(ell as i64))?;
    let zz = crate::object::base::global_value(
        c,
        MODULE,
        "ZZ",
        Value::Domain(bela_polys::domain::Dom::ZZ),
    )?;
    let zero = if !c.host.exports_containers() {
        Value::Int(c.host.int(&Value::int(0))?)
    } else {
        crate::object::base::construct(c, &zz, vec![Value::int(0)], vec![])?
    };
    let count =
        c.host.index_integer(&count)?.to_i64().ok_or_else(|| {
            Error::Overflow("cannot fit 'int' into an index-sized integer".into())
        })?;
    for _ in 0..count {
        coefficients.push(zero.clone());
    }
    let col = super::nf_module9::helper(c, "to_col", vec![super::nf_module9::owned(coefficients)])?;
    c.host
        .call_kw(&this, vec![col], vec![("denom".into(), denominator)])
}

/// `element_from_rational(self, a)`
pub static POWERBASIS_ELEMENT_FROM_RATIONAL: Op = Op::method(
    "PowerBasis.element_from_rational",
    "sympy.polys.numberfields.modules.PowerBasis.element_from_rational",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    powerbasis_element_from_rational,
)
.borrow_objects();

fn powerbasis_element_from_rational(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let one = c.host.call_object(&a.value(0), vec![Value::int(0)])?;
    super::nf_module9::multiply(c, &one, &a.value(1))
}

/// `mult_tab(self)`
pub static POWERBASIS_MULT_TAB: Op = Op::method(
    "PowerBasis.mult_tab",
    "sympy.polys.numberfields.modules.PowerBasis.mult_tab",
    "PowerBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasis_mult_tab,
)
.borrow_objects();

fn powerbasis_mult_tab(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if none(c, &get(c, &this, "_mult_tab")?) {
        method(c, &this, "compute_mult_tab", vec![])?;
    }
    get(c, &this, "_mult_tab")
}

/// `represent(self, elt)`
pub static POWERBASIS_REPRESENT: Op = Op::method(
    "PowerBasis.represent",
    "sympy.polys.numberfields.modules.PowerBasis.represent",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("elt", Ty::Any)],
    Ty::Any,
    powerbasis_represent,
)
.borrow_objects();

fn powerbasis_represent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let elt = a.value(1);
    if crate::object::compare::equal(c, &get(c, &elt, "module")?, &this)?
        && crate::object::compare::equal(c, &get(c, &elt, "denom")?, &Value::int(1))?
    {
        return method(c, &elt, "column", vec![]);
    }
    Err(crate::error::NativeError::Raised {
        module: "sympy.polys.numberfields.exceptions",
        class: "ClosureFailure",
        args: vec![Value::str("Element not representable in ZZ[theta].")],
        message: "Element not representable in ZZ[theta].".into(),
    })
}

/// `starts_with_unity(self)`
pub static POWERBASIS_STARTS_WITH_UNITY: Op = Op::method(
    "PowerBasis.starts_with_unity",
    "sympy.polys.numberfields.modules.PowerBasis.starts_with_unity",
    "PowerBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasis_starts_with_unity,
)
.borrow_objects();

fn powerbasis_starts_with_unity(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Ok(Value::Bool(true))
}

crate::register_ops! {
    POWERBASIS_COMPUTE_MULT_TAB,
    POWERBASIS_ELEMENT_FROM_ANP,
    POWERBASIS_ELEMENT_FROM_ALG_NUM,
    POWERBASIS_ELEMENT_FROM_POLY,
    POWERBASIS_ELEMENT_FROM_RATIONAL,
    POWERBASIS_MULT_TAB,
    POWERBASIS_REPRESENT,
    POWERBASIS_STARTS_WITH_UNITY,
    POWERBASIS_INIT,
    POWERBASIS_REPR,
    POWERBASIS_EQ,
    POWERBASIS_ELEMENT_FROM_REP_AND_MOD,
}

/// `__init__(self, T)`
pub static POWERBASIS_INIT: Op = Op::method(
    "PowerBasis.__init__",
    "sympy.polys.numberfields.modules.PowerBasis.__init__",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("T", Ty::Any)],
    Ty::Any,
    powerbasis_init,
)
.borrow_objects();

fn powerbasis_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut t = a.value(1);
    let mut k = Value::None;
    let algebraic = c.host.instance_of(
        &t,
        &Value::Class("sympy.polys.domains.algebraicfield.AlgebraicField".into()),
    )?;
    if algebraic {
        k = t.clone();
        t = method(c, &get(c, &t, "ext")?, "minpoly_of_element", vec![])?;
    }
    t = method(
        c,
        &t,
        "set_domain",
        vec![Value::Domain(bela_polys::domain::Dom::ZZ)],
    )?;
    set(c, &this, "K", k)?;
    set(c, &this, "T", t.clone())?;
    let n = method(c, &t, "degree", vec![])?;
    set(c, &this, "_n", n)?;
    set(c, &this, "_mult_tab", Value::None)?;
    Ok(Value::None)
}

/// `__repr__(self)`
pub static POWERBASIS_REPR: Op = Op::method(
    "PowerBasis.__repr__",
    "sympy.polys.numberfields.modules.PowerBasis.__repr__",
    "PowerBasis",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasis_repr,
)
.borrow_objects();

fn powerbasis_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expression = method(c, &get(c, &a.value(0), "T")?, "as_expr", vec![])?;
    Ok(Value::str(&format!(
        "PowerBasis({})",
        c.host.format_object(&expression)?
    )))
}

/// `__eq__(self, other)`
pub static POWERBASIS_EQ: Op = Op::method(
    "PowerBasis.__eq__",
    "sympy.polys.numberfields.modules.PowerBasis.__eq__",
    "PowerBasis",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    powerbasis_eq,
)
.borrow_objects();

fn powerbasis_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if is_class(c, &a.value(1), "PowerBasis")? {
        let left = get(c, &a.value(0), "T")?;
        let right = get(c, &a.value(1), "T")?;
        if !c.host.exports_containers()
            && (match &(left) {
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
            return method(c, &left, "eq", vec![right]);
        }
        return c.host.rich_compare("==", &left, &right);
    }
    Ok(Value::NotImplemented)
}

/// `_element_from_rep_and_mod(self, rep, mod)`
pub static POWERBASIS_ELEMENT_FROM_REP_AND_MOD: Op = Op::method(
    "PowerBasis._element_from_rep_and_mod",
    "sympy.polys.numberfields.modules.PowerBasis._element_from_rep_and_mod",
    "PowerBasis",
    &[
        pos("self", Ty::Any),
        pos("rep", Ty::Any),
        pos("mod", Ty::Any),
    ],
    Ty::Any,
    powerbasis_element_from_rep_and_mod,
)
.borrow_objects();

fn powerbasis_element_from_rep_and_mod(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let modulus = a.value(2);
    let expected = method(c, &get(c, &get(c, &this, "T")?, "rep")?, "to_list", vec![])?;
    if !super::nf_module9::equal(c, &modulus, &expected)? {
        let message = "Element does not appear to be in the same field.";
        return Err(crate::error::NativeError::Raised {
            module: "sympy.polys.polyerrors",
            class: "UnificationFailed",
            args: vec![Value::str(message)],
            message: message.into(),
        });
    }
    crate::object::attr::call_lazy(c, &this, "element_from_poly", || {
        Ok(vec![super::nf_module9::polynomial(
            c,
            vec![a.value(1), get(c, &get(c, &this, "T")?, "gen")?],
            vec![],
        )?])
    })
}

fn n_property(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, v, "_n")
}
fn field_property(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, v, "K")
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.PowerBasis",
    name: "PowerBasis",
    module: MODULE,
    properties: &[
        Property {
            name: "n",
            get: n_property,
            set: None,
        },
        Property {
            name: "number_field",
            get: field_property,
            set: None,
        },
    ],
    methods: &[
        &POWERBASIS_COMPUTE_MULT_TAB,
        &POWERBASIS_ELEMENT_FROM_ANP,
        &POWERBASIS_ELEMENT_FROM_ALG_NUM,
        &POWERBASIS_ELEMENT_FROM_POLY,
        &POWERBASIS_ELEMENT_FROM_RATIONAL,
        &POWERBASIS_MULT_TAB,
        &POWERBASIS_REPRESENT,
        &POWERBASIS_STARTS_WITH_UNITY,
        &POWERBASIS_INIT,
        &POWERBASIS_REPR,
        &POWERBASIS_EQ,
        &POWERBASIS_ELEMENT_FROM_REP_AND_MOD,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[&super::nf_module9::CLASS],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
