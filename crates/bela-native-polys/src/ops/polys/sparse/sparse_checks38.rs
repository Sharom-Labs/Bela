//! Source validation and coefficient protocols of the general sparse owner.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
use crate::object::{attr, base, compare, generator, instance, iter, list, set, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

const MODULE: &str = "sympy.polys.rings";

pub static POLYELEMENT_ALMOSTEQ: Op = Op::method(
    "PolyElement.almosteq",
    "sympy.polys.rings.PolyElement.almosteq",
    "PolyElement",
    &[
        pos("p1", Ty::Any),
        pos("p2", Ty::Any),
        opt("tolerance", Ty::Any, Lit::None),
    ],
    Ty::Any,
    polyelement_almosteq,
)
.borrow_objects();
pub static POLYELEMENT_CLEAR_DENOMS: Op = Op::method(
    "PolyElement.clear_denoms",
    "sympy.polys.rings.PolyElement.clear_denoms",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_clear_denoms,
)
.borrow_objects();
pub static POLYELEMENT_CHECK: Op = Op::method(
    "PolyElement._check",
    "sympy.polys.rings.PolyElement._check",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_check,
)
.borrow_objects();

fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn length(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let function = global(c, "len")?;
    if matches!(function, Value::Builtin("len")) {
        Ok(Value::Int(
            num_bigint::BigInt::from(c.host.len_object(value)?).into(),
        ))
    } else {
        base::construct(c, &function, vec![value.clone()], vec![])
    }
}
fn keys_set(c: &Ctx<'_>, owner: &Value) -> Result<Value> {
    let constructor = global(c, "set")?;
    let keys = attr::call(c, owner, "keys", vec![])?;
    if matches!(constructor, Value::Builtin("set")) {
        Ok(Value::Shared(
            set::from_iterable(c, set::Flavor::Set, &keys)?.object(),
        ))
    } else {
        base::construct(c, &constructor, vec![keys], vec![])
    }
}
fn polyelement_almosteq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let right = super::sparse_element_general14::source_owner(c, a.value(1))?;
    let tolerance = a.value(2);
    let ring = attr::get(c, &left, "ring")?;
    if c.truthy(&attr::call(c, &ring, "is_element", vec![right.clone()])?)? {
        let left_keys = keys_set(c, &left)?;
        let right_keys = keys_set(c, &right)?;
        if c.truthy(&compare::rich_not_equal(c, &left_keys, &right_keys)?)? {
            return Ok(Value::Bool(false));
        }
        let almosteq = attr::get(c, &attr::get(c, &ring, "domain")?, "almosteq")?;
        let keys = iter::of(c, &attr::call(c, &left, "keys", vec![])?)?;
        while let Some(key) = c.host.next_object(&keys)? {
            let x = slot::get_item(c, &left, &key)?;
            let y = slot::get_item(c, &right, &key)?;
            if !c.truthy(&base::construct(
                c,
                &almosteq,
                vec![x, y, tolerance.clone()],
                vec![],
            )?)? {
                return Ok(Value::Bool(false));
            }
        }
        return Ok(Value::Bool(true));
    }
    if c.truthy(
        &c.host
            .rich_compare(">", &length(c, &left)?, &Value::int(1))?,
    )? {
        return Ok(Value::Bool(false));
    }
    let right = match attr::call(c, &attr::get(c, &ring, "domain")?, "convert", vec![right]) {
        Ok(value) => value,
        Err(error) => {
            let class = base::global_value(
                c,
                MODULE,
                "CoercionFailed",
                Value::Class("CoercionFailed".into()),
            )?;
            let caught = c.host.exception_matches(&error, &class)?;
            if caught {
                return Ok(Value::Bool(false));
            }
            return Err(error);
        }
    };
    // This branch returns the callback's exact object, unlike the loop above.
    let almosteq = attr::get(c, &attr::get(c, &ring, "domain")?, "almosteq")?;
    let left = attr::call(c, &left, "const", vec![])?;
    base::construct(c, &almosteq, vec![left, right, tolerance], vec![])
}
fn polyelement_clear_denoms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = a.value(0);
    let domain = attr::get(c, &attr::get(c, &owner, "ring")?, "domain")?;
    if !c.truthy(&attr::get(c, &domain, "is_Field")?)?
        || !c.truthy(&attr::get(c, &domain, "has_assoc_Ring")?)?
    {
        return Ok(Value::Tuple(vec![attr::get(c, &domain, "one")?, owner]));
    }
    let owner = super::sparse_element_general14::source_owner(c, owner)?;
    let ground_ring = attr::call(c, &domain, "get_ring", vec![])?;
    let mut common = attr::get(c, &ground_ring, "one")?;
    let lcm = attr::get(c, &ground_ring, "lcm")?;
    let denom = attr::get(c, &domain, "denom")?;
    let mut coefficient = None;
    {
        let coefficients = iter::of(c, &attr::call(c, &owner, "values", vec![])?)?;
        while let Some(value) = c.host.next_object(&coefficients)? {
            let coefficient = coefficient.insert(value);
            let denominator = base::construct(c, &denom, vec![coefficient.clone()], vec![])?;
            common = base::construct(c, &lcm, vec![common, denominator], vec![])?;
        }
    }
    // Resolve new before evaluating its list-comprehension argument.
    let new = attr::get(c, &owner, "new")?;
    let mut scaled = vec![];
    {
        let terms = iter::of(c, &attr::call(c, &owner, "items", vec![])?)?;
        let mut bindings = [Value::None, Value::None];
        while let Some(term) = c.host.next_object(&terms)? {
            bindings = super::ddm_object10::unpack_shape(c, &term)?;
            drop(term);
            let product = crate::raw_ops::binary(c, crate::Arith::Mul, &bindings[1], &common)?;
            scaled.push(Value::Tuple(vec![bindings[0].clone(), product]));
        }
        drop(bindings);
    }
    let polynomial = base::construct(
        c,
        &new,
        vec![Value::Shared(list::new(scaled).object())],
        vec![],
    )?;
    Ok(Value::Tuple(vec![common, polynomial]))
}
fn assert_true(c: &Ctx<'_>, value: Value) -> Result<()> {
    if c.truthy(&value)? {
        Ok(())
    } else {
        Err(Error::Assertion(String::new()).into())
    }
}
fn instance_test(c: &Ctx<'_>, value: &Value, name: &'static str, fallback: Value) -> Result<Value> {
    let predicate = global(c, "isinstance")?;
    let class = base::global_value(
        c,
        MODULE,
        name,
        if name == "int" {
            Value::Builtin("int")
        } else {
            fallback
        },
    )?;
    let class = if matches!(class, Value::Builtin("int")) {
        Value::Class("int".into())
    } else {
        class
    };
    if matches!(predicate, Value::Builtin("isinstance")) {
        Ok(Value::Bool(c.host.instance_of(value, &class)?))
    } else {
        base::construct(c, &predicate, vec![value.clone(), class], vec![])
    }
}
fn polyelement_check(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let owner = super::sparse_element_general14::source_owner(c, a.value(0))?;
    assert_true(
        c,
        instance_test(
            c,
            &owner,
            "PolyElement",
            Value::ClassIdentity(super::sparse_element_general14::CLASS.identity()),
        )?,
    )?;
    let ring = attr::get(c, &owner, "ring")?;
    // Both native source owners and existing mathematical parent leaves carry
    // nominal classes, not an attribute-based profile.
    let ring_class = if instance::of(&ring).is_some() {
        Value::ClassIdentity(super::ring_general14::CLASS.identity())
    } else {
        Value::Class("PolyRing".into())
    };
    assert_true(c, instance_test(c, &ring, "PolyRing", ring_class)?)?;
    let domain = attr::get(c, &attr::get(c, &owner, "ring")?, "domain")?;
    assert_true(
        c,
        instance_test(c, &domain, "Domain", Value::Class("Domain".into()))?,
    )?;
    let terms = iter::of(c, &attr::call(c, &owner, "items", vec![])?)?;
    while let Some(term) = c.host.next_object(&terms)? {
        let [monomial, coefficient] = super::ddm_object10::unpack_shape(c, &term)?;
        assert_true(c, attr::call(c, &domain, "of_type", vec![coefficient])?)?;
        let size = length(c, &monomial)?;
        let ngens = attr::get(c, &attr::get(c, &owner, "ring")?, "ngens")?;
        assert_true(c, compare::rich_equal(c, &size, &ngens)?)?;
        let all = global(c, "all")?;
        let exponents = iter::of(c, &monomial)?;
        let checks = generator::generator(vec![exponents], |c, locals| {
            let Some(exponent) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let integer = instance_test(c, &exponent, "int", Value::Class("int".into()))?;
            if !c.truthy(&integer)? {
                return Ok(Some(integer));
            }
            c.host
                .rich_compare(">=", &exponent, &Value::int(0))
                .map(Some)
        });
        let valid = if matches!(all, Value::Builtin("all")) {
            let mut valid = true;
            while let Some(check) = c.host.next_object(&checks)? {
                if !c.truthy(&check)? {
                    valid = false;
                    break;
                }
            }
            Value::Bool(valid)
        } else {
            base::construct(c, &all, vec![checks], vec![])?
        };
        assert_true(c, valid)?;
    }
    Ok(Value::None)
}
crate::register_ops! { POLYELEMENT_ALMOSTEQ, POLYELEMENT_CHECK, POLYELEMENT_CLEAR_DENOMS, }

// A6.4: source domain flags on existing immutable mathematical domain leaves.
static DOMAIN_FLAGS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "Domain",
    attrs: &[
        ("is_QQ", |c, value| {
            let domain = c
                .domain(value)?
                .ok_or_else(|| Error::Type("expected a domain".into()))?;
            Ok(Value::Bool(matches!(domain, bela_polys::domain::Dom::QQ)))
        }),
        ("is_Field", |c, value| {
            let domain = c
                .domain(value)?
                .ok_or_else(|| Error::Type("expected a domain".into()))?;
            Ok(Value::Bool(domain.is_field()))
        }),
        ("is_Composite", |c, value| {
            use bela_polys::agca::AgcaRing;
            let domain = c
                .domain(value)?
                .ok_or_else(|| Error::Type("expected a domain".into()))?;
            Ok(Value::Bool(
                domain.is_composite()
                    || domain
                        .agca()
                        .is_some_and(|ring| !matches!(ring, AgcaRing::Quot(_))),
            ))
        }),
        ("domain", |c, value| {
            use bela_polys::{agca::AgcaRing, domain::Dom};
            let domain = c
                .domain(value)?
                .ok_or_else(|| Error::Type("expected a domain".into()))?;
            let ground = match domain {
                Dom::Poly(ring) | Dom::Frac(ring) => Some(ring.dom.clone()),
                Dom::FF(_) | Dom::ZZ_I => Some(Dom::ZZ),
                Dom::Alg(_) | Dom::QQ_I => Some(Dom::QQ),
                Dom::Agca(ring) if !matches!(ring.as_ref(), AgcaRing::Quot(_)) => {
                    Some(ring.ground_dom().clone())
                }
                _ => None,
            };
            ground.map(Value::Domain).ok_or_else(|| {
                Error::Attribute(format!(
                    "'{}' object has no attribute 'domain'",
                    c.host.type_name(value),
                ))
                .into()
            })
        }),
        ("has_assoc_Ring", |c, value| {
            let domain = c
                .domain(value)?
                .ok_or_else(|| Error::Type("expected a domain".into()))?;
            Ok(Value::Bool(domain.has_assoc_ring()))
        }),
    ],
};
crate::register_value_attrs! { DOMAIN_FLAGS, }
