//! Term multiplication for source records and detached polynomial carriers.
use crate::object::{attr, base, compare, iter};
use crate::op::{Ty, pos};
use crate::{Args, Arith, Ctx, Op, Result, Value};
use num_traits::{Signed, ToPrimitive};
use std::sync::Arc;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};

pub static MUL_TERM: Op = Op::method(
    "PolyElement.mul_term",
    "sympy.polys.rings.PolyElement.mul_term",
    "PolyElement",
    &[pos("self", Ty::Any), pos("term", Ty::Any)],
    Ty::Any,
    multiply,
)
.borrow_objects();

pub static MUL_MONOM: Op = Op::method(
    "PolyElement.mul_monom",
    "sympy.polys.rings.PolyElement.mul_monom",
    "PolyElement",
    &[pos("self", Ty::Any), pos("monom", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let monomial = a.value(1);
        super::slim_po3_sparse::validate_unsigned_literal(c, &monomial)?;
        if !super::slim_po3_publish::source_instance(c, &this)? {
            let (ring, _) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
            return detached(
                c,
                &this,
                &monomial,
                &Value::element(&ring.dom, ring.dom.one()),
            );
        }
        let multiply = attr::get(c, &attr::get(c, &this, "ring")?, "monomial_mul")?;
        let entries = iter::of(c, &attr::call(c, &this, "items", vec![])?)?;
        let mut terms = Vec::new();
        while let Some(entry) = c.host.next_object(&entries)? {
            let entry = super::slim_po3_monomials::unpack(c, &entry, 2)?;
            let key = base::construct(
                c,
                &multiply,
                vec![entry[0].clone(), monomial.clone()],
                vec![],
            )?;
            super::slim_po3_sparse::check_monomial_bounds(c, &key)?;
            terms.push(Value::Tuple(vec![key, entry[1].clone()]));
        }
        attr::call(c, &this, "new", vec![Value::List(terms)])
    },
)
.borrow_objects();

fn multiply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let term = super::slim_po3_monomials::unpack(c, &a.value(1), 2)?;
    super::slim_po3_sparse::validate_unsigned_literal(c, &term[0])?;
    let this = a.value(0);
    if !super::slim_po3_publish::source_instance(c, &this)? {
        return detached(c, &this, &term[0], &term[1]);
    }
    if !c.host.truthy(&this)? || !c.host.truthy(&term[1])? {
        return attr::get(c, &attr::get(c, &this, "ring")?, "zero");
    }
    let zero = attr::get(c, &attr::get(c, &this, "ring")?, "zero_monom")?;
    if c.host.truthy(&compare::rich_equal(c, &term[0], &zero)?)? {
        return attr::call(c, &this, "mul_ground", vec![term[1].clone()]);
    }
    let monomial_mul = attr::get(c, &attr::get(c, &this, "ring")?, "monomial_mul")?;
    let entries = iter::of(c, &attr::call(c, &this, "items", vec![])?)?;
    let mut terms = Vec::new();
    while let Some(entry) = c.host.next_object(&entries)? {
        let entry = super::slim_po3_monomials::unpack(c, &entry, 2)?;
        let monomial = base::construct(
            c,
            &monomial_mul,
            vec![entry[0].clone(), term[0].clone()],
            vec![],
        )?;
        super::slim_po3_sparse::check_monomial_bounds(c, &monomial)?;
        let coefficient = crate::raw_ops::binary(c, Arith::Mul, &entry[1], &term[1])?;
        terms.push(Value::Tuple(vec![monomial, coefficient]));
    }
    attr::call(c, &this, "new", vec![Value::List(terms)])
}

fn detached(c: &Ctx<'_>, this: &Value, monomial: &Value, coefficient: &Value) -> Result<Value> {
    let iterator = iter::of(c, monomial)?;
    let mut exponents = Vec::new();
    while let Some(exponent) = c.host.next_object(&iterator)? {
        let exponent = c.host.index_integer(&exponent)?.to_big();
        let value = exponent.to_usize().ok_or_else(|| {
            bela_core::Error::Overflow(
                if exponent.is_negative() {
                    "can't convert negative int to unsigned"
                } else {
                    "Python int too large to convert to C unsigned long"
                }
                .into(),
            )
        })?;
        exponents.push(value);
    }
    let bounds: Vec<u64> = exponents.iter().map(|&n| n as u64).collect();
    let (_, poly) = super::slim_po3_evaluate::small_snapshot(c, this)?;
    poly.check_mul_monom(&bounds)
        .map_err(crate::ops::polys::dense::perr)?;
    // The receiver is evaluated before the coefficient conversion callback.
    let (ring, poly) = super::slim_po3_evaluate::small_snapshot(c, this)?;
    let coefficient = crate::elements::convert(c, coefficient, &ring.dom)?;
    let result = poly.mul_term(&exponents, &coefficient);
    Ok(Value::element(
        &Dom::Poly(result.ring.clone()),
        Coef::Poly(Arc::new(result)),
    ))
}
crate::register_ops! { MUL_TERM, MUL_MONOM }
