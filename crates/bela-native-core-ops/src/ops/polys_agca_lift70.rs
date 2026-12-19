//! Quotient-ring free-module lifting through live source fields.
//! Scaffolded with just new-op --class FreeModuleQuotientRing.
use crate::object::{attr, base, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static LIFT: Op = Op::method(
    "FreeModuleQuotientRing.lift",
    "sympy.polys.agca.modules.FreeModuleQuotientRing.lift",
    "FreeModuleQuotientRing",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    lift,
)
.borrow_objects();
pub static UNLIFT: Op = Op::method(
    "FreeModuleQuotientRing.unlift",
    "sympy.polys.agca.modules.FreeModuleQuotientRing.unlift",
    "FreeModuleQuotientRing",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    unlift,
)
.borrow_objects();
fn lift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let quotient = attr::get(c, &a.value(0), "quot")?;
    let convert = attr::get(c, &quotient, "convert")?;
    let iterator = iter::of(c, &a.value(1))?;
    let mut values = Vec::new();
    while let Some(element) = c.host.next_object(&iterator)? {
        values.push(attr::get(c, &element, "data")?);
    }
    base::construct(
        c,
        &convert,
        vec![Value::Shared(list::new(values).object())],
        vec![],
    )
}
fn unlift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let convert = attr::get(c, &a.value(0), "convert")?;
    let data = attr::get(c, &a.value(1), "data")?;
    base::construct(c, &convert, vec![data], vec![])
}
// Existing immutable mathematical carriers expose their data, not a new
// class profile. Runtime and general-instance owners retain their own lookup.
static MODULE_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "FreeModuleQuotientRing",
    attrs: &[("quot", |_, value| {
        let __n16_source_51 = value;
        let Some(module) = bela_native_polys::models::transport::agca_module(&__n16_source_51)
        else {
            unreachable!("module metadata")
        };
        let bela_polys::agca::ModKind::Free(bela_polys::agca::module::FreeKind::QuotientRing {
            quot,
        }) = &module.kind
        else {
            unreachable!("quotient module metadata")
        };
        Ok(Value::AgcaModule(quot.clone()))
    })],
};
static ELEMENT_FIELDS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "QuotientRingElement",
    attrs: &[
        ("ring", |_, value| {
            let __n16_source_67 = value;
            let Some(element) = bela_native_polys::models::transport::elem(&__n16_source_67)
            else {
                unreachable!("quotient element metadata")
            };
            Ok(Value::Domain(element.dom.clone()))
        }),
        ("data", |_, value| {
            let __n16_source_73 = value;
            let Some(element) = bela_native_polys::models::transport::elem(&__n16_source_73)
            else {
                unreachable!("quotient element metadata")
            };
            let Some(bela_polys::agca::AgcaRing::Quot(ring)) = element.dom.agca() else {
                unreachable!("quotient domain metadata")
            };
            let bela_polys::domain::Coef::Quot(data) = &element.coef else {
                unreachable!("quotient coefficient metadata")
            };
            if let (
                Some(bela_polys::agca::AgcaRing::Global(base)),
                bela_polys::domain::Coef::Poly(poly),
            ) = (ring.base.agca(), data.as_ref())
            {
                return Ok(Value::DensePolynomial(std::sync::Arc::new(
                    crate::dense_polynomial::DensePolynomialValue {
                        rep: poly.to_dense(),
                        lev: base.ring.ngens() - 1,
                        dom: base.dom.clone(),
                        raw_rep: None,
                        source: None,
                    },
                )));
            }
            Ok(Value::element(&ring.base, (**data).clone()))
        }),
    ],
};
crate::register_value_attrs! { MODULE_FIELDS, ELEMENT_FIELDS, }
crate::register_ops! { LIFT, UNLIFT, }
