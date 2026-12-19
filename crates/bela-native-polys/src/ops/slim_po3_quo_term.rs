//! Source term division, including its definition-time captured hooks.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{
    attr, base,
    callable::{self, Function},
    iter,
};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

fn divide(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let env = c.host.tuple_items(&a.value(0))?;
    let left = super::slim_po3_monomials::unpack(c, &a.value(1), 2)?;
    let right = super::slim_po3_monomials::unpack(c, &a.value(2), 2)?;
    let monomial = if c
        .host
        .truthy(&c.host.rich_compare("==", &right[0], &env[2])?)?
    {
        left[0].clone()
    } else {
        base::construct(c, &env[1], vec![left[0].clone(), right[0].clone()], vec![])?
    };
    if c.host.same_object(&monomial, &Value::None) {
        return Ok(Value::None);
    }
    if !field
        && c.host
            .truthy(&crate::raw_ops::remainder(c, &left[1], &right[1])?)?
    {
        return Ok(Value::None);
    }
    let coefficient = base::construct(c, &env[0], vec![left[1].clone(), right[1].clone()], vec![])?;
    Ok(Value::Tuple(vec![monomial, coefficient]))
}
macro_rules! callback {
    ($name:ident, $path:literal, $field:literal) => {
        pub static $name: Op = Op::function(
            $path,
            concat!("sympy_bela._runtime.po3.", $path),
            &[
                pos("env", Ty::Any),
                pos("a_lm_a_lc", Ty::Any),
                pos("b_lm_b_lc", Ty::Any),
            ],
            Ty::Any,
            |c, a| divide(c, a, $field),
        )
        .borrow_objects();
    };
}
callback!(FIELD_DIV, "_slim_po3_field_term_div", true);
callback!(RING_DIV, "_slim_po3_ring_term_div", false);

pub static TERM_DIV: Op = Op::method(
    "PolyElement._term_div",
    "sympy.polys.rings.PolyElement._term_div",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let zero = attr::get(c, &attr::get(c, &this, "ring")?, "zero_monom")?;
        let domain = attr::get(c, &attr::get(c, &this, "ring")?, "domain")?;
        let quotient = attr::get(c, &domain, "quo")?;
        let monomial_div = attr::get(c, &attr::get(c, &this, "ring")?, "monomial_div")?;
        let field = c.host.truthy(&attr::get(c, &domain, "is_Field")?)?;
        Ok(callable::function(Function {
            op: if field { &FIELD_DIV } else { &RING_DIV },
            captures: Value::Tuple(vec![quotient, monomial_div, zero]),
            capture_names: &["domain_quo", "monomial_div", "zm"],
            defaults: vec![],
            name: "term_div",
            qualname: "PolyElement._term_div.<locals>.term_div",
            module: "sympy_bela.polys.rings",
        }))
    },
)
.borrow_objects();

pub static QUO_TERM: Op = Op::method(
    "PolyElement.quo_term",
    "sympy.polys.rings.PolyElement.quo_term",
    "PolyElement",
    &[pos("self", Ty::Any), pos("term", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let term = super::slim_po3_monomials::unpack(c, &a.value(1), 2)?;
        // Check the divisor coefficient before inspecting the monomial; an
        // invalid exponent does not mask division by zero.
        if !c.host.truthy(&term[1])? {
            return Err(Error::ZeroDivision("polynomial division".into()).into());
        }
        super::slim_po3_sparse::validate_nonnegative_literal(c, &term[0], false)?;
        if !super::slim_po3_publish::source_instance(c, &this)? {
            use num_traits::{Signed, ToPrimitive};
            let mut monomial = vec![];
            let mut wide = false;
            for value in iter::items(c, &term[0])? {
                let integer = c.host.index_integer(&value)?.to_big();
                if integer.is_negative() {
                    return Err(
                        Error::Overflow("can't convert negative int to unsigned".into()).into(),
                    );
                }
                if let Some(exponent) = integer.to_usize() {
                    monomial.push(exponent);
                } else {
                    wide = true;
                    monomial.push(0); // only the arity is inspected in the wide case
                }
            }
            let (ring, polynomial) = super::slim_po3_evaluate::small_snapshot(c, &this)?;
            let coefficient = crate::elements::convert(c, &term[1], &ring.dom)?;
            let result = if wide {
                if coefficient.is_zero() {
                    return Err(Error::ZeroDivision("polynomial division".into()).into());
                }
                if monomial.len() != ring.ngens() {
                    return Err(Error::InvalidArgument(
                        "monomial does not match the ring arity".into(),
                    )
                    .into());
                }
                // `small_snapshot` proves every stored exponent fits usize.
                // A divisor beyond that range cannot divide any term.
                bela_polys::rings::SPoly::zero(&ring)
            } else {
                polynomial
                    .quo_term(&monomial, &coefficient)
                    .map_err(crate::ops::polys::dense::perr)?
            };
            return Ok(Value::element(
                &bela_polys::domain::Dom::Poly(ring),
                bela_polys::domain::Coef::Poly(std::sync::Arc::new(result)),
            ));
        }
        if !c.host.truthy(&this)? {
            return attr::get(c, &attr::get(c, &this, "ring")?, "zero");
        }
        let zero = attr::get(c, &attr::get(c, &this, "ring")?, "zero_monom")?;
        if c.host
            .truthy(&c.host.rich_compare("==", &term[0], &zero)?)?
        {
            return attr::call(c, &this, "quo_ground", vec![term[1].clone()]);
        }
        let divider = attr::call(c, &this, "_term_div", vec![])?;
        let entries = iter::of(c, &attr::call(c, &this, "iterterms", vec![])?)?;
        let mut terms = vec![];
        while let Some(entry) = c.host.next_object(&entries)? {
            let result = base::construct(c, &divider, vec![entry, a.value(1)], vec![])?;
            terms.push(result);
        }
        // The source first computes all quotients, then filters None.
        terms.retain(|value| !c.host.same_object(value, &Value::None));
        attr::call(c, &this, "new", vec![Value::List(terms)])
    },
)
.borrow_objects();

crate::register_ops! { FIELD_DIV, RING_DIV, TERM_DIV, QUO_TERM }
