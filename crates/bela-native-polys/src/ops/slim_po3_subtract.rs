//! Source sparse subtraction, sharing addition's coercion/parent protocols.
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Ty, pos};
use crate::ops::polys::sparse_add22::{domain_new, items, nested, owner};
use crate::{Arith, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static SUBTRACT: Op = Op::method(
    "PolyElement.__sub__",
    "sympy.polys.rings.PolyElement.__sub__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    |c, a| {
        if !super::slim_po3_publish::source_instance(c, &a.value(0))? {
            return detached(c, &a.value(0), &a.value(1), false);
        }
        let left = owner(c, a.value(0))?;
        let right = a.value(1);
        if !c.truthy(&right)? {
            return attr::call(c, &left, "copy", vec![]);
        }
        let ring = attr::get(c, &left, "ring")?;
        if c.truthy(&attr::call(c, &ring, "is_element", vec![right.clone()])?)? {
            let output = attr::call(c, &left, "copy", vec![])?;
            let get = attr::get(c, &output, "get")?;
            let zero = attr::get(c, &attr::get(c, &ring, "domain")?, "zero")?;
            let iterator = items(c, &owner(c, right)?)?;
            while let Some(pair) = c.host.next_object(&iterator)? {
                let [key, coefficient] = crate::ops::polys::ddm_object10::unpack_shape(c, &pair)?;
                let old = base::construct(c, &get, vec![key.clone(), zero.clone()], vec![])?;
                let value = crate::raw_ops::binary(c, Arith::Sub, &old, &coefficient)?;
                if c.truthy(&value)? {
                    slot::set_item(c, &output, key, value)?;
                } else {
                    slot::del_item(c, &output, &key)?;
                }
            }
            return Ok(output);
        }
        if let Some(value) = nested(c, &ring, &right, &left, "__rsub__")? {
            return Ok(value);
        }
        let Some(coefficient) = domain_new(c, &ring, right)? else {
            return Ok(Value::NotImplemented);
        };
        let output = attr::call(c, &left, "copy", vec![])?;
        let zero = attr::get(c, &ring, "zero_monom")?;
        if !slot::contains(c, &attr::call(c, &left, "keys", vec![])?, &zero)? {
            slot::set_item(c, &output, zero, crate::raw_ops::negate(c, &coefficient)?)?;
        } else if c.truthy(&compare::rich_equal(
            c,
            &coefficient,
            &slot::get_item(c, &output, &zero)?,
        )?)? {
            slot::del_item(c, &output, &zero)?;
        } else {
            let old = slot::get_item(c, &output, &zero)?;
            let value = inplace(c, "-", Arith::Sub, &old, &coefficient)?;
            slot::set_item(c, &output, zero, value)?;
        }
        Ok(output)
    },
)
.borrow_objects();

pub static REFLECTED_SUBTRACT: Op = Op::method(
    "PolyElement.__rsub__",
    "sympy.polys.rings.PolyElement.__rsub__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        if !super::slim_po3_publish::source_instance(c, &a.value(0))? {
            return detached(c, &a.value(0), &a.value(1), true);
        }
        let left = owner(c, a.value(0))?;
        let ring = attr::get(c, &left, "ring")?;
        let Some(coefficient) = domain_new(c, &ring, a.value(1))? else {
            return Ok(Value::NotImplemented);
        };
        let mut output = attr::get(c, &ring, "zero")?;
        let keys = iter::of(c, &left)?;
        while let Some(key) = c.host.next_object(&keys)? {
            let value = crate::raw_ops::negate(c, &slot::get_item(c, &left, &key)?)?;
            slot::set_item(c, &output, key, value)?;
        }
        output = inplace(c, "+", Arith::Add, &output, &coefficient)?;
        Ok(output)
    },
)
.borrow_objects();
fn inplace(
    c: &Ctx<'_>,
    symbol: &str,
    arithmetic: Arith,
    left: &Value,
    right: &Value,
) -> Result<Value> {
    if let Some(value) = c.host.inplace_operator(symbol, left, right)? {
        Ok(value)
    } else {
        crate::raw_ops::binary(c, arithmetic, left, right)
    }
}
// Intrinsic coefficients have no mutable source attributes. Keep their
// existing mathematical domain (including opaque Named generators) instead
// of fabricating a source parent merely to compare or subtract two leaves.
fn detached(c: &Ctx<'_>, left: &Value, right: &Value, reflected: bool) -> Result<Value> {
    use bela_polys::domain::Dom;
    let Some((domain @ Dom::Poly(_), left)) = crate::elements::element_of(c, left)? else {
        return Err(bela_core::Error::Type("expected a PolyElement".into()).into());
    };
    let Dom::Poly(ring) = &domain else {
        unreachable!()
    };
    let right = match crate::elements::element_of(c, right)? {
        Some((Dom::Poly(other), coefficient)) if other == *ring => coefficient,
        Some((Dom::Poly(other), coefficient)) if ring.dom == Dom::Poly(other.clone()) => domain
            .convert_from(&coefficient, &ring.dom)
            .map_err(crate::ops::polys::dense::perr)?,
        Some((Dom::Poly(_), _)) => return Ok(Value::NotImplemented),
        _ => {
            if c.host.builtin_type_is(right, "bool", false)? {
                return Ok(Value::NotImplemented);
            }
            let ground = match crate::elements::convert(c, right, &ring.dom) {
                Ok(coefficient) => coefficient,
                Err(_) => return Ok(Value::NotImplemented),
            };
            domain
                .convert_from(&ground, &ring.dom)
                .map_err(crate::ops::polys::dense::perr)?
        }
    };
    let coefficient = if reflected {
        domain.sub(&right, &left)
    } else {
        domain.sub(&left, &right)
    };
    Ok(Value::element(&domain, coefficient))
}
crate::register_ops! { SUBTRACT, REFLECTED_SUBTRACT }
