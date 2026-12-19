//! Shared-table operations of `sympy.polys.numberfields.modules` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use super::nf_module9::{MODULE, get, method, method_kw};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `as_expr(self, x=None)`
pub static POWERBASISELEMENT_AS_EXPR: Op = Op::method(
    "PowerBasisElement.as_expr",
    "sympy.polys.numberfields.modules.PowerBasisElement.as_expr",
    "PowerBasisElement",
    &[pos("self", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    powerbasiselement_as_expr,
)
.borrow_objects();

fn powerbasiselement_as_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let x = a.value(1);
    let x = if c.host.truthy(&x)? {
        x
    } else {
        get(c, &this, "generator")?
    };
    let poly = method(c, &this, "poly", vec![x])?;
    method(c, &poly, "as_expr", vec![])
}

/// `inverse(self)`
pub static POWERBASISELEMENT_INVERSE: Op = Op::method(
    "PowerBasisElement.inverse",
    "sympy.polys.numberfields.modules.PowerBasisElement.inverse",
    "PowerBasisElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasiselement_inverse,
)
.borrow_objects();

fn powerbasiselement_inverse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let poly = method(c, &this, "poly", vec![])?;
    let inverse =
        super::nf_module9::method_lazy(c, &poly, "invert", || Ok(vec![get(c, &this, "T")?]))?;
    method(
        c,
        &get(c, &this, "module")?,
        "element_from_poly",
        vec![inverse],
    )
}

/// `norm(self, T=None)`
pub static POWERBASISELEMENT_NORM: Op = Op::method(
    "PowerBasisElement.norm",
    "sympy.polys.numberfields.modules.PowerBasisElement.norm",
    "PowerBasisElement",
    &[pos("self", Ty::Any), opt("T", Ty::Any, Lit::None)],
    Ty::Any,
    powerbasiselement_norm,
)
.borrow_objects();

fn powerbasiselement_norm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let t = a.value(1);
    let t = if c.host.truthy(&t)? {
        t
    } else {
        get(c, &this, "T")?
    };
    let x = get(c, &t, "gen")?;
    let polynomial = method_kw(c, &this, "numerator", vec![], vec![("x".into(), x)])?;
    let resultant = method(c, &t, "resultant", vec![polynomial])?;
    let denom = get(c, &this, "denom")?;
    let n = get(c, &this, "n")?;
    let power = super::nf_module9::power(c, &denom, &n)?;
    crate::raw_ops::floor_divide(c, &resultant, &power)
}

/// `numerator(self, x=None)`
pub static POWERBASISELEMENT_NUMERATOR: Op = Op::method(
    "PowerBasisElement.numerator",
    "sympy.polys.numberfields.modules.PowerBasisElement.numerator",
    "PowerBasisElement",
    &[pos("self", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    powerbasiselement_numerator,
)
.borrow_objects();

fn powerbasiselement_numerator(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let x = a.value(1);
    let x = if c.host.truthy(&x)? {
        x
    } else {
        get(c, &get(c, &this, "T")?, "gen")?
    };
    let coeffs = get(c, &this, "coeffs")?;
    let reversed = crate::object::iter::reversed(c, &coeffs)?;
    let zz = crate::object::base::global_value(
        c,
        MODULE,
        "ZZ",
        Value::Domain(bela_polys::domain::Dom::ZZ),
    )?;
    super::nf_module9::polynomial(c, vec![reversed, x], vec![("domain".into(), zz)])
}

/// `poly(self, x=None)`
pub static POWERBASISELEMENT_POLY: Op = Op::method(
    "PowerBasisElement.poly",
    "sympy.polys.numberfields.modules.PowerBasisElement.poly",
    "PowerBasisElement",
    &[pos("self", Ty::Any), opt("x", Ty::Any, Lit::None)],
    Ty::Any,
    powerbasiselement_poly,
)
.borrow_objects();

fn powerbasiselement_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let numerator = method_kw(
        c,
        &this,
        "numerator",
        vec![],
        vec![("x".into(), a.value(1))],
    )?;
    super::nf_module9::poly_floor(c, &numerator, &get(c, &this, "denom")?)
}

/// `to_ANP(self)`
pub static POWERBASISELEMENT_TO_ANP: Op = Op::method(
    "PowerBasisElement.to_ANP",
    "sympy.polys.numberfields.modules.PowerBasisElement.to_ANP",
    "PowerBasisElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasiselement_to_anp,
)
.borrow_objects();

fn powerbasiselement_to_anp(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let rep = method(c, &get(c, &this, "QQ_col")?, "flat", vec![])?;
    let rep = crate::object::iter::reversed(c, &rep)?;
    let rep = super::nf_module9::owned(super::nf_module9::items(c, &rep)?);
    let qq = crate::object::base::global_value(
        c,
        MODULE,
        "QQ",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )?;
    let modulus = super::nf_module9::method_lazy(c, &qq, "map", || {
        Ok(vec![method(
            c,
            &get(c, &get(c, &this, "T")?, "rep")?,
            "to_list",
            vec![],
        )?])
    })?;
    let domain = crate::object::base::global_value(
        c,
        MODULE,
        "QQ",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )?;
    crate::object::base::call_global(
        c,
        MODULE,
        "ANP",
        vec![rep, modulus, domain],
        vec![],
        |c, args| {
            let dom = super::domains::dom(c, &args[2])?;
            let rep = crate::object::argument::adapt(c, args[0].clone())?;
            let modulus = crate::object::argument::adapt(c, args[1].clone())?;
            let rep = super::anp::dup_arg(c, &rep, &dom, true)?;
            let modulus = super::anp::dup_arg(c, &modulus, &dom, false)?;
            let value = super::anp::AnpValue::reduced(rep, modulus, dom)?;
            Ok(Value::Anp(std::sync::Arc::new(value)))
        },
    )
}

/// `to_alg_num(self)`
pub static POWERBASISELEMENT_TO_ALG_NUM: Op = Op::method(
    "PowerBasisElement.to_alg_num",
    "sympy.polys.numberfields.modules.PowerBasisElement.to_alg_num",
    "PowerBasisElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    powerbasiselement_to_alg_num,
)
.borrow_objects();

fn powerbasiselement_to_alg_num(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let k = get(c, &get(c, &this, "module")?, "number_field")?;
    if c.host.truthy(&k)? {
        return crate::object::attr::call_lazy(c, &k, "to_alg_num", || {
            Ok(vec![method(c, &this, "to_ANP", vec![])?])
        });
    }
    let message = "No associated AlgebraicField";
    Err(crate::error::NativeError::Raised {
        module: "sympy.polys.numberfields.exceptions",
        class: "StructureError",
        args: vec![Value::str(message)],
        message: message.into(),
    })
}

crate::register_ops! {
    POWERBASISELEMENT_AS_EXPR,
    POWERBASISELEMENT_INVERSE,
    POWERBASISELEMENT_NORM,
    POWERBASISELEMENT_NUMERATOR,
    POWERBASISELEMENT_POLY,
    POWERBASISELEMENT_TO_ANP,
    POWERBASISELEMENT_TO_ALG_NUM,
    POWERBASISELEMENT_RFLOORDIV,
    POWERBASISELEMENT_NEGATIVE_POWER,
}

/// `__rfloordiv__(self, a)`
pub static POWERBASISELEMENT_RFLOORDIV: Op = Op::method(
    "PowerBasisElement.__rfloordiv__",
    "sympy.polys.numberfields.modules.PowerBasisElement.__rfloordiv__",
    "PowerBasisElement",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    powerbasiselement_rfloordiv,
)
.borrow_objects();

fn powerbasiselement_rfloordiv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let inverse = method(c, &a.value(0), "inverse", vec![])?;
    super::nf_module9::multiply(c, &inverse, &a.value(1))
}

/// `_negative_power(self, e, modulo=None)`
pub static POWERBASISELEMENT_NEGATIVE_POWER: Op = Op::method(
    "PowerBasisElement._negative_power",
    "sympy.polys.numberfields.modules.PowerBasisElement._negative_power",
    "PowerBasisElement",
    &[
        pos("self", Ty::Any),
        pos("e", Ty::Any),
        opt("modulo", Ty::Any, Lit::None),
    ],
    Ty::Any,
    powerbasiselement_negative_power,
)
.borrow_objects();

fn powerbasiselement_negative_power(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let inverse = method(c, &a.value(0), "inverse", vec![])?;
    let exponent = a.value(1);
    let exponent = if c.host.exports_containers() {
        c.host
            .call_function("builtins", "abs", vec![exponent], vec![])?
    } else if c.host.compare("<", &exponent, &Value::int(0))? {
        super::nf_module9::negate(c, &exponent)?
    } else {
        exponent
    };
    super::nf_module9::power(c, &inverse, &exponent)
}

fn defining_polynomial(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    get(c, &get(c, v, "module")?, "T")
}
fn rational(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let col = get(c, v, "col")?;
    if !c.host.exports_containers()
        && let Some(m) = crate::models::transport::domain_matrix(&(&col))
    {
        let (rows, cols) = m.shape();
        let tail = m.extract(
            &(1..rows).collect::<Vec<_>>(),
            &(0..cols).collect::<Vec<_>>(),
        );
        return Ok(Value::Bool(tail.to_dense().is_zero_matrix()));
    }
    let slice = |start| {
        Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start,
            stop: Value::None,
            step: Value::None,
            original: None,
        }))
    };
    let tail = crate::object::slot::get_item(
        c,
        &col,
        &Value::Tuple(vec![slice(Value::int(1)), slice(Value::None)]),
    )?;
    get(c, &tail, "is_zero_matrix")
}
fn generator(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let k = get(c, &get(c, v, "module")?, "number_field")?;
    if c.host.truthy(&k)? && c.host.truthy(&get(c, &get(c, &k, "ext")?, "is_aliased")?)? {
        return get(c, &get(c, &k, "ext")?, "alias");
    }
    get(c, &get(c, v, "T")?, "gen")
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.numberfields.modules.PowerBasisElement",
    name: "PowerBasisElement",
    module: MODULE,
    properties: &[
        Property {
            name: "T",
            get: defining_polynomial,
            set: None,
        },
        Property {
            name: "is_rational",
            get: rational,
            set: None,
        },
        Property {
            name: "generator",
            get: generator,
            set: None,
        },
    ],
    methods: &[
        &POWERBASISELEMENT_AS_EXPR,
        &POWERBASISELEMENT_INVERSE,
        &POWERBASISELEMENT_NORM,
        &POWERBASISELEMENT_NUMERATOR,
        &POWERBASISELEMENT_POLY,
        &POWERBASISELEMENT_TO_ANP,
        &POWERBASISELEMENT_TO_ALG_NUM,
        &POWERBASISELEMENT_RFLOORDIV,
        &POWERBASISELEMENT_NEGATIVE_POWER,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[
        &super::nf_module_element9::CLASS,
        &super::integer_powerable9::CLASS,
    ],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
