//! Sparse parent methods: metadata is read through the shared graph, math stays here.
use super::{element_state, parents};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Ty, pos},
};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    rings::{PolyRing, SPoly},
};
fn receiver(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Arc<PolyRing>> {
    c.poly_ring(&a.value(0))?
        .filter(|(_, f)| *f == field)
        .map(|(r, _)| r)
        .ok_or_else(|| {
            Error::Type(format!(
                "expected a {}",
                if field { "FracField" } else { "PolyRing" }
            ))
            .into()
        })
}
macro_rules! method {
 ($id:ident,$class:literal,$module:literal,$name:literal,[$($p:expr),*],$body:expr)=>{
 pub static $id:Op=Op::method(concat!($class,".",$name),concat!("sympy.polys.",$module,".",$class,".",$name),$class,&[pos("self",Ty::Any),$($p),*],Ty::Any,$body);
 };
}
pub static R_IS_ELEMENT: Op = Op::method(
    "PolyRing.is_element",
    "sympy.polys.rings.PolyRing.is_element",
    "PolyRing",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    super::ring_general14::polyring_is_element,
)
.borrow_objects();
pub static F_IS_ELEMENT: Op = Op::method(
    "FracField.is_element",
    "sympy.polys.fields.FracField.is_element",
    "FracField",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    super::field_general14::fracfield_is_element,
)
.borrow_objects();
pub use super::ring_general14::POLYRING_DOMAIN_NEW as R_DOMAIN_NEW;
method!(
    F_DOMAIN_NEW,
    "FracField",
    "fields",
    "domain_new",
    [pos("element", Ty::Any)],
    |c, a| {
        let r = receiver(c, a, true)?;
        Ok(Value::element(
            &r.dom,
            crate::elements::convert(c, &a.value(1), &r.dom)?,
        ))
    }
);
pub use super::ring_general14::POLYRING_MONOMIAL_BASIS as R_MONOMIAL_BASIS;
pub static R_TO_DOMAIN: Op = Op::method(
    "PolyRing.to_domain",
    "sympy.polys.rings.PolyRing.to_domain",
    "PolyRing",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| to_domain(c, a, false),
)
.borrow_objects();
pub static F_TO_DOMAIN: Op = Op::method(
    "FracField.to_domain",
    "sympy.polys.fields.FracField.to_domain",
    "FracField",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| to_domain(c, a, true),
)
.borrow_objects();
fn to_domain(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let this = a.value(0);
    let shared = match &this {
        Value::Shared(parent) => Some(parent.clone()),
        _ => c.host.shared_object(&this)?,
    };
    if let Some(parent) = shared
        && crate::object::instance::of(&Value::Shared(parent.clone())).is_some()
    {
        return crate::object::base::call_global(
            c,
            if field {
                "sympy.polys.fields"
            } else {
                "sympy.polys.rings"
            },
            if field {
                "FractionField"
            } else {
                "PolynomialRing"
            },
            vec![this],
            vec![],
            |c, _| {
                super::compound_domain_owned::from_parent(
                    c,
                    &Value::Shared(parent),
                    field,
                    &Value::None,
                    &Value::None,
                )?
                .ok_or_else(|| Error::Type("expected a source parent".into()).into())
            },
        );
    }
    Ok(Value::Domain(crate::runtime::context::ring_domain(
        &receiver(c, a, field)?,
        field,
    )))
}
fn switch(c: &Ctx<'_>, a: &Args, field: bool) -> Result<Value> {
    let this = a.value(0);
    let shared = match &this {
        Value::Shared(object) => Some(object.clone()),
        _ => c.host.shared_object(&this)?,
    };
    if shared.is_some_and(|object| crate::object::instance::of(&Value::Shared(object)).is_some()) {
        // The source constructors read the current fields, not a mathematical
        // snapshot. Resolve the constructor before any property callbacks.
        // to_field imports FracField from fields; to_ring uses fields.PolyRing.
        let (name, spec) = if field {
            ("FracField", &super::field_general14::CLASS)
        } else {
            ("PolyRing", &super::ring_general14::CLASS)
        };
        let constructor = crate::object::base::global_value(
            c,
            "sympy.polys.fields",
            name,
            Value::ClassIdentity(spec.identity()),
        )?;
        let symbols = crate::object::attr::get(c, &this, "symbols")?;
        let domain = crate::object::attr::get(c, &this, "domain")?;
        let order = crate::object::attr::get(c, &this, "order")?;
        return crate::object::base::construct(
            c,
            &constructor,
            vec![symbols, domain, order],
            vec![],
        );
    }
    let r = receiver(c, a, !field)?;
    let next = PolyRing::with_order(r.symbols.clone(), r.dom.clone(), r.order);
    Ok(parents::value(next, field))
}
method!(R_TO_FIELD, "PolyRing", "rings", "to_field", [], |c, a| {
    switch(c, a, true)
});
method!(F_TO_RING, "FracField", "fields", "to_ring", [], |c, a| {
    switch(c, a, false)
});
method!(
    R_GROUND_NEW,
    "PolyRing",
    "rings",
    "ground_new",
    [pos("coeff", Ty::Any)],
    |c, a| {
        let r = receiver(c, a, false)?;
        let coefficient = crate::elements::convert(c, &a.value(1), &r.dom)?;
        owned(&r, SPoly::ground(&r, coefficient))
    }
);
fn owned(r: &Arc<PolyRing>, poly: SPoly) -> Result<Value> {
    let parent = parents::state(r.clone(), false);
    let storage = element_state::storage(Dom::Poly(r.clone()), Coef::Poly(Arc::new(poly)));
    element_state::value(&storage, &parent.object())
}
pub static R_SYMMETRIC_POLY: Op = Op::method(
    "PolyRing.symmetric_poly",
    "sympy.polys.rings.PolyRing.symmetric_poly",
    "PolyRing",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        use num_traits::ToPrimitive;
        let owner = a.value(0);
        let shared = match &owner {
            Value::Shared(shared) => Some(shared.clone()),
            _ => c.host.shared_object(&owner)?,
        };
        if shared
            .is_some_and(|shared| crate::object::instance::of(&Value::Shared(shared)).is_some())
        {
            return source_symmetric_poly(c, &owner, &a.value(1));
        }
        let r = receiver(c, a, false)?;
        let input = a.value(1);
        if c.host.compare("<", &input, &Value::int(0))?
            || c.host.compare(">", &input, &Value::int(r.ngens() as i64))?
        {
            let n = c.host.to_str(&input)?;
            let peers = parents::polynomial_peers(&parents::state(r.clone(), false))?;
            let mut strings = vec![];
            for p in peers.generators {
                let s = p
                    .lock()
                    .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?;
                strings.push(crate::elements::sstr(&s.dom, s.scalar())?);
            }
            let tuple = format!(
                "({}{})",
                strings.join(", "),
                if strings.len() == 1 { "," } else { "" }
            );
            return Err(Error::InvalidArgument(format!(
                "Cannot generate symmetric polynomial of order {n} for {tuple}"
            ))
            .into());
        }
        let integer = c.host.int(&input)?.to_big();
        if integer.sign() == num_bigint::Sign::Minus {
            return Err(Error::InvalidArgument("r must be non-negative".into()).into());
        }
        let Some(n) = integer.to_usize().filter(|n| *n <= r.ngens()) else {
            return owned(&r, SPoly::zero(&r));
        };
        let mut poly = SPoly::zero(&r);
        fn visit(
            r: &Arc<PolyRing>,
            poly: &mut SPoly,
            monomial: &mut [usize],
            start: usize,
            left: usize,
        ) {
            if left == 0 {
                poly.terms.insert(monomial.to_vec(), r.dom.one());
                return;
            }
            for i in start..=r.ngens() - left {
                monomial[i] = 1;
                visit(r, poly, monomial, i + 1, left - 1);
                monomial[i] = 0;
            }
        }
        visit(&r, &mut poly, &mut vec![0; r.ngens()], 0, n);
        owned(&r, poly)
    },
)
.borrow_objects();

/// Indexing compares the live parent generators, not fresh mathematical ones.
pub fn index(c: &Ctx<'_>, r: &Arc<PolyRing>, value: &Value) -> Result<Value> {
    use num_traits::ToPrimitive;
    if value.is_none() {
        return Ok(Value::int(if r.ngens() == 0 { -1 } else { 0 }));
    }
    if matches!(value, Value::Int(_) | Value::Bool(_)) {
        let i = c.host.int(value)?.to_big();
        let n = num_bigint::BigInt::from(r.ngens());
        if i >= num_bigint::BigInt::from(0) && i < n {
            return Ok(value.clone());
        }
        if i >= -&n && i <= num_bigint::BigInt::from(-1) {
            return Ok(Value::int((-i - 1u8).to_i64().unwrap()));
        }
        return Err(Error::InvalidArgument(format!("invalid generator index: {i}")).into());
    }
    let display = c.host.to_str(value)?;
    if let Some((Dom::Poly(other), coefficient)) = crate::elements::element_of(c, value)?
        && other == *r
    {
        for (i, storage) in parents::polynomial_peers(&parents::state(r.clone(), false))?
            .generators
            .iter()
            .enumerate()
        {
            let current = storage
                .lock()
                .map_err(|_| Error::Runtime("coefficient state poisoned".into()))?
                .scalar()
                .clone();
            if coefficient == *current {
                return Ok(Value::int(i as i64));
            }
        }
        return Err(Error::InvalidArgument(format!("invalid generator: {display}")).into());
    }
    if c.string_value(value).is_some() {
        return Err(Error::InvalidArgument(format!("invalid generator: {display}")).into());
    }
    Err(Error::InvalidArgument(format!(
        "expected a polynomial generator, an integer, a string or None, got {display}"
    ))
    .into())
}
/// Preserve the detached fraction carrier's original index contract.
pub fn field_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = receiver(c, a, true)?;
    let input = a.value(1);
    if let Some((Dom::Frac(other), Coef::Frac(frac))) = crate::elements::element_of(c, &input)?
        && other == r
    {
        if !frac.denom.is_one() {
            return Err(Error::InvalidArgument("f.denom should be 1".into()).into());
        }
        let value = Value::element(
            &Dom::Poly(r.clone()),
            Coef::Poly(Arc::new(frac.numer.clone())),
        );
        return index(c, &r, &value);
    }
    Err(Error::InvalidArgument(format!(
        "expected a <bound method FracElement.raw_new of 0>, got {} instead",
        c.host.to_str(&input)?
    ))
    .into())
}
method!(
    R_FROM_LIST,
    "PolyRing",
    "rings",
    "from_list",
    [pos("element", Ty::Any)],
    |c, a| {
        let r = receiver(c, a, false)?;
        if r.ngens() == 0 {
            // dmp_to_dict at level -1 accepts only trees of empty lists;
            // a scalar leaf fails through its ordinary len protocol.
            let mut pending = vec![(a.value(1), 0usize)];
            while let Some((value, depth)) = pending.pop() {
                if depth >= 1000 {
                    return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
                }
                let length = c.host.sequence_len(&value)?;
                for i in (0..length).rev() {
                    pending.push((c.host.sequence_item(&value, i)?, depth + 1));
                }
            }
            return owned(&r, SPoly::zero(&r));
        }
        let dense = super::dense::dmp_in(c, &a.value(1), r.ngens() - 1, &r.dom)?;
        owned(&r, SPoly::from_dense(&r, &dense))
    }
);

/// The general source parent path must publish through term_new and observe
/// its live fields at each source read, rather than return an intrinsic owner.
fn source_symmetric_poly(c: &Ctx<'_>, owner: &Value, n: &Value) -> Result<Value> {
    use crate::object::{attr, base, generator, iter, slot};
    const MODULE: &str = "sympy.polys.rings";
    let global = |name: &'static str| base::global_value(c, MODULE, name, Value::Builtin(name));
    if c.truthy(&c.host.rich_compare("<", n, &Value::int(0))?)?
        || c.truthy(
            &c.host
                .rich_compare(">", n, &attr::get(c, owner, "ngens")?)?,
        )?
    {
        let gens = attr::get(c, owner, "gens")?;
        return Err(Error::InvalidArgument(format!(
            "Cannot generate symmetric polynomial of order {} for {}",
            c.host.to_str(n)?,
            c.host.to_str(&gens)?
        ))
        .into());
    }
    if !c.truthy(n)? {
        return attr::get(c, owner, "one");
    }
    let mut poly = attr::get(c, owner, "zero")?;
    let subsets = global("subsets")?;
    let range = global("range")?;
    let stop = attr::get(c, owner, "ngens")?;
    let indices = if matches!(range, Value::Builtin("range")) {
        super::sparse_square22::source_range(c, range, stop)?
    } else {
        base::construct(c, &range, vec![stop], vec![])?
    };
    let integer = global("int")?;
    let count = if matches!(integer, Value::Builtin("int")) {
        Value::Int(c.host.int(n)?)
    } else {
        base::construct(c, &integer, vec![n.clone()], vec![])?
    };
    let subsets = if matches!(subsets, Value::Builtin("subsets")) {
        let op = crate::method_dispatch::operation("sympy.utilities.iterables.subsets")
            .ok_or_else(|| Error::Unsupported("subsets operation is not installed".into()))?;
        op.run(
            c,
            &crate::bind(op, vec![indices, count], Vec::<(String, Value)>::new())?,
        )?
    } else {
        base::construct(c, &subsets, vec![indices, count], vec![])?
    };
    let subsets = iter::of(c, &subsets)?;
    while let Some(subset) = c.host.next_object(&subsets)? {
        let tuple = global("tuple")?;
        let range = global("range")?;
        let stop = attr::get(c, owner, "ngens")?;
        let indices = if matches!(range, Value::Builtin("range")) {
            super::sparse_square22::source_range(c, range, stop)?
        } else {
            base::construct(c, &range, vec![stop], vec![])?
        };
        let indices = iter::of(c, &indices)?;
        let next_exponent =
            |c: &Ctx<'_>, indices: &Value, subset: &Value| -> Result<Option<Value>> {
                let Some(i) = c.host.next_object(indices)? else {
                    return Ok(None);
                };
                let integer = base::global_value(c, MODULE, "int", Value::Builtin("int"))?;
                let member = Value::Bool(slot::contains(c, subset, &i)?);
                let exponent = if matches!(integer, Value::Builtin("int")) {
                    Value::Int(c.host.int(&member)?)
                } else {
                    base::construct(c, &integer, vec![member], vec![])?
                };
                Ok(Some(exponent))
            };
        let monom = if matches!(tuple, Value::Builtin("tuple")) {
            // Default tuple consumption is immediate. Keep the live iterator,
            // membership and int lookup while avoiding a resumable frame.
            let locals = [indices, subset];
            let mut parts = Vec::new();
            while let Some(exponent) = next_exponent(c, &locals[0], &locals[1])? {
                parts.push(exponent);
            }
            Value::Tuple(parts)
        } else {
            let exponents = generator::generator(vec![indices, subset], move |c, locals| {
                next_exponent(c, &locals[0], &locals[1])
            });
            base::construct(c, &tuple, vec![exponents], vec![])?
        };
        let method = attr::get(c, owner, "term_new")?;
        let one = attr::get(c, &attr::get(c, owner, "domain")?, "one")?;
        let term = base::construct(c, &method, vec![monom, one], vec![])?;
        poly = if let Some(value) = c.host.inplace_operator("+", &poly, &term)? {
            value
        } else {
            crate::raw_ops::binary(c, crate::Arith::Add, &poly, &term)?
        };
    }
    Ok(poly)
}
