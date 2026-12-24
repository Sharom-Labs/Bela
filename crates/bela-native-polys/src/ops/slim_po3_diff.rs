//! Sparse differentiation through live parent methods or detached kernels.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, iter, slot};
use crate::op::{Ty, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};
use std::sync::Arc;

pub static DIFF: Op = Op::method(
    "PolyElement.diff",
    "sympy.polys.rings.PolyElement.diff",
    "PolyElement",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    differentiate,
)
.borrow_objects();

fn differentiate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if !super::slim_po3_publish::source_instance(c, &this)? {
        let (ring, _) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
        let index = super::slim_po3_parents::index(c, &ring, Some(&a.value(1)))? as usize;
        let (_, poly) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
        let poly = poly.diff_in(index);
        return Ok(Value::element(
            &Dom::Poly(poly.ring.clone()),
            Coef::Poly(Arc::new(poly)),
        ));
    }
    let ring = attr::get(c, &this, "ring")?;
    let index = attr::call(c, &ring, "index", vec![a.value(1)])?;
    let basis = attr::call(c, &ring, "monomial_basis", vec![index.clone()])?;
    let result = attr::get(c, &ring, "zero")?;
    let terms = iter::of(c, &attr::call(c, &this, "iterterms", vec![])?)?;
    while let Some(term) = c.host.next_object(&terms)? {
        let term = super::slim_po3_monomials::unpack(c, &term, 2)?;
        if c.host.truthy(&slot::get_item(c, &term[0], &index)?)? {
            let exponent = attr::call(
                c,
                &ring,
                "monomial_ldiv",
                vec![term[0].clone(), basis.clone()],
            )?;
            let coefficient = attr::call_lazy(c, &ring, "domain_new", || {
                Ok(vec![crate::raw_ops::binary(
                    c,
                    Arith::Mul,
                    &term[1],
                    &slot::get_item(c, &term[0], &index)?,
                )?])
            })?;
            // Modulo p the derivative of x**p is 0.
            if c.host.truthy(&coefficient)? {
                slot::set_item(c, &result, exponent, coefficient)?;
            }
        }
    }
    Ok(result)
}
/// Quotient-rule differentiation. The source captures new before either
/// numerator/denominator derivative can rebind the builder.
pub static FRAC_DIFF: Op = Op::method(
    "FracElement.diff",
    "sympy.polys.fields.FracElement.diff",
    "FracElement",
    &[pos("f", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let variable = a.value(1);
        let intrinsic = !c.host.exports_containers()
            && (match &(variable) {
                Value::Payload(__n16_payload_0)
                    if crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
                {
                    let _ = crate::models::transport::ELEM
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor");
                    true
                }
                Value::Shared(_) => true,
                _ => false,
            })
            && !super::slim_po3_publish::source_instance(c, &variable)?;
        let x = if intrinsic
            && matches!(
                crate::elements::element_of(c, &variable)?,
                Some((Dom::Frac(_), _))
            ) {
            let denominator = super::slim_po3_fraction::child(c, &variable, "denom")?;
            let one = match crate::elements::element_of(c, &denominator)? {
                Some((_, Coef::Poly(poly))) => poly.is_one(),
                Some((_, Coef::BigPoly(poly))) => poly.is_one(),
                _ => false,
            };
            if !one {
                return Err(bela_core::Error::InvalidArgument("f.denom should be 1".into()).into());
            }
            // Retain an intrinsic owner's numerator alias; immutable value
            // carriers instead publish their existing mathematical component.
            super::slim_po3_fraction::child(c, &variable, "numer")?
        } else {
            attr::call(c, &variable, "to_poly", vec![])?
        };
        if !super::slim_po3_publish::source_instance(c, &this)? {
            let Some((Dom::Frac(ring), coefficient)) = crate::elements::element_of(c, &this)?
            else {
                return Err(bela_core::Error::Type("expected a FracElement".into()).into());
            };
            let Coef::Frac(f) = coefficient else {
                return Err(bela_core::Error::NotImplemented(
                    "this polynomial operation requires machine-word exponents".into(),
                )
                .into());
            };
            let index = super::slim_po3_parents::index(c, &ring, Some(&x))? as usize;
            let numer = f
                .numer
                .diff_in(index)
                .mul(&f.denom)
                .sub(&f.numer.mul(&f.denom.diff_in(index)));
            let result = bela_polys::fields::SFrac::new(numer, f.denom.pow(2))
                .map_err(crate::ops::polys::dense::perr)?;
            return Ok(Value::element(
                &Dom::Frac(result.ring.clone()),
                Coef::Frac(Arc::new(result)),
            ));
        }
        attr::call_lazy(c, &this, "new", || {
            let left = attr::call(c, &attr::get(c, &this, "numer")?, "diff", vec![x.clone()])?;
            let left =
                crate::raw_ops::binary(c, Arith::Mul, &left, &attr::get(c, &this, "denom")?)?;
            let right_numer = attr::get(c, &this, "numer")?;
            let right_diff =
                attr::call(c, &attr::get(c, &this, "denom")?, "diff", vec![x.clone()])?;
            let right = crate::raw_ops::binary(c, Arith::Mul, &right_numer, &right_diff)?;
            let numer = crate::raw_ops::binary(c, Arith::Sub, &left, &right)?;
            let denom =
                super::slim_po3_evaluate::power(c, &attr::get(c, &this, "denom")?, &Value::int(2))?;
            Ok(vec![numer, denom])
        })
    },
)
.borrow_objects();
crate::register_ops! { DIFF, FRAC_DIFF }
