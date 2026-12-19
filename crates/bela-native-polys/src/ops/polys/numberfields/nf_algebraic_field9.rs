//! Canonical algebraic-field metadata over the existing numberfield kernels.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::object::{attr, value::ValueAttrs};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub static ALGEBRAICFIELD_TO_ALG_NUM: Op = Op::method(
    "AlgebraicField.to_alg_num",
    "sympy.polys.domains.algebraicfield.AlgebraicField.to_alg_num",
    "AlgebraicField",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| {
        let ext = attr::get(c, &a.value(0), "ext")?;
        attr::call(c, &ext, "field_element", vec![a.value(1)])
    },
)
.borrow_objects();

fn ext(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let __n16_source_24 = value;
    let Some(bela_polys::domain::Dom::Alg(field)) =
        crate::models::transport::domain(&__n16_source_24)
    else {
        return Err(bela_core::Error::Type("expected an algebraic field".into()).into());
    };
    let number = c.core.field_algnum(field);
    let variable = c.core.dummy(Some("x"), &[], None)?;
    let mp = Value::poly(
        bela_polytools::poly::Poly {
            rep: bela_polys::densebasic::Dmp::L(
                number
                    .minpoly
                    .into_iter()
                    .map(bela_polys::domain::Coef::Rat)
                    .collect(),
            ),
            gens: vec![variable],
            dom: bela_polys::domain::Dom::QQ,
        },
        true,
    );
    let coefficients = Value::List(number.scoeffs.into_iter().map(Value::Expr).collect());
    super::nf_algebraic_support9::construct(
        c,
        vec![
            Value::Tuple(vec![mp, Value::Expr(number.root)]),
            coefficients,
            number.alias.map(Value::Expr).unwrap_or(Value::None),
        ],
        vec![],
    )
}
static ATTRS: ValueAttrs = ValueAttrs {
    class: "AlgebraicField",
    attrs: &[("ext", ext)],
};
crate::register_value_attrs! { ATTRS, }
crate::register_ops! { ALGEBRAICFIELD_TO_ALG_NUM, }
