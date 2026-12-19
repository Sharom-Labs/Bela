//! Source control flow of sparse cofactors; numerical leaves remain in polys.
use crate::object::{attr, base, iter, slot};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

macro_rules! method {
    ($id:ident, $name:literal, $first:literal, $body:ident) => {
        pub static $id: Op = Op::method(
            concat!("PolyElement.", $name),
            concat!("sympy.polys.rings.PolyElement.", $name),
            "PolyElement",
            &[pos($first, Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(POLYELEMENT_GCD_ZERO, "_gcd_zero", "f", zero);
method!(POLYELEMENT_GCD_MONOM, "_gcd_monom", "f", monomial);
method!(POLYELEMENT_GCD, "_gcd", "f", dispatch);
method!(POLYELEMENT_GCD_QQ, "_gcd_QQ", "self", rational_gcd);
method!(POLYELEMENT_GCD_ZZ, "_gcd_ZZ", "f", integer_gcd);

fn unpack(c: &Ctx<'_>, value: &Value) -> Result<[Value; 3]> {
    let values = super::slim_po3_monomials::unpack(c, value, 3)?;
    Ok([values[0].clone(), values[1].clone(), values[2].clone()])
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<[Value; 2]> {
    crate::ops::polys::sparse_element_general14::unpack_pair(c, value)
}
fn apply(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    base::construct(c, function, args, vec![])
}

pub fn cofactors(c: &Ctx<'_>, f: &Value, g: &Value) -> Result<Value> {
    if !c.host.truthy(f)? && !c.host.truthy(g)? {
        let zero = attr::get(c, &attr::get(c, f, "ring")?, "zero")?;
        return Ok(Value::Tuple(vec![zero.clone(), zero.clone(), zero]));
    } else if !c.host.truthy(f)? {
        return attr::call(c, f, "_gcd_zero", vec![g.clone()]);
    } else if !c.host.truthy(g)? {
        let [h, cfg, cff] = unpack(c, &attr::call(c, g, "_gcd_zero", vec![f.clone()])?)?;
        return Ok(Value::Tuple(vec![h, cff, cfg]));
    } else if slot::len(c, f)? == 1 {
        return attr::call(c, f, "_gcd_monom", vec![g.clone()]);
    } else if slot::len(c, g)? == 1 {
        let [h, cfg, cff] = unpack(c, &attr::call(c, g, "_gcd_monom", vec![f.clone()])?)?;
        return Ok(Value::Tuple(vec![h, cff, cfg]));
    }
    let [divisors, deflated] = pair(c, &attr::call(c, f, "deflate", vec![g.clone()])?)?;
    let [f, g] = pair(c, &deflated)?;
    let triple = attr::call(c, &f, "_gcd", vec![g])?;
    let triple = crate::elements::publication::result(c, triple)?;
    let [h, cff, cfg] = unpack(c, &triple)?;
    Ok(Value::Tuple(vec![
        attr::call(c, &h, "inflate", vec![divisors.clone()])?,
        attr::call(c, &cff, "inflate", vec![divisors.clone()])?,
        attr::call(c, &cfg, "inflate", vec![divisors])?,
    ]))
}

fn zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ring = attr::get(c, &a.value(0), "ring")?;
    let one = attr::get(c, &ring, "one")?;
    let zero = attr::get(c, &ring, "zero")?;
    let g = a.value(1);
    if c.host.truthy(&attr::get(c, &g, "is_nonnegative")?)? {
        Ok(Value::Tuple(vec![g, zero, one]))
    } else {
        Ok(Value::Tuple(vec![
            crate::raw_ops::negate(c, &g)?,
            zero,
            crate::raw_ops::negate(c, &one)?,
        ]))
    }
}

fn monomial(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let g = a.value(1);
    let ring = attr::get(c, &f, "ring")?;
    let domain = attr::get(c, &ring, "domain")?;
    let ground_gcd = attr::get(c, &domain, "gcd")?;
    let ground_quo = attr::get(c, &domain, "quo")?;
    let monomial_gcd = attr::get(c, &ring, "monomial_gcd")?;
    let monomial_ldiv = attr::get(c, &ring, "monomial_ldiv")?;
    let terms = iter::items(c, &attr::call(c, &f, "iterterms", vec![])?)?;
    let first = terms
        .first()
        .ok_or_else(|| bela_core::Error::Index("list index out of range".into()))?;
    let [mf, cf] = pair(c, first)?;
    let (mut mgcd, mut cgcd) = (mf.clone(), cf.clone());
    let terms = iter::of(c, &attr::call(c, &g, "iterterms", vec![])?)?;
    while let Some(term) = c.host.next_object(&terms)? {
        let [mg, cg] = pair(c, &term)?;
        mgcd = apply(c, &monomial_gcd, vec![mgcd, mg])?;
        cgcd = apply(c, &ground_gcd, vec![cgcd, cg])?;
    }
    let h = attr::call(
        c,
        &f,
        "new",
        vec![Value::List(vec![Value::Tuple(vec![
            mgcd.clone(),
            cgcd.clone(),
        ])])],
    )?;
    let quotient_monom = apply(c, &monomial_ldiv, vec![mf, mgcd.clone()])?;
    let quotient_coeff = apply(c, &ground_quo, vec![cf, cgcd.clone()])?;
    let cff = attr::call(
        c,
        &f,
        "new",
        vec![Value::List(vec![Value::Tuple(vec![
            quotient_monom,
            quotient_coeff,
        ])])],
    )?;
    let terms = iter::of(c, &attr::call(c, &g, "iterterms", vec![])?)?;
    let mut quotient = Vec::new();
    while let Some(term) = c.host.next_object(&terms)? {
        let [mg, cg] = pair(c, &term)?;
        quotient.push(Value::Tuple(vec![
            apply(c, &monomial_ldiv, vec![mg, mgcd.clone()])?,
            apply(c, &ground_quo, vec![cg, cgcd.clone()])?,
        ]));
    }
    let cfg = attr::call(c, &f, "new", vec![Value::List(quotient)])?;
    Ok(Value::Tuple(vec![h, cff, cfg]))
}

fn dispatch(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let g = a.value(1);
    let ring = attr::get(c, &f, "ring")?;
    let domain = attr::get(c, &ring, "domain")?;
    if c.host.truthy(&attr::get(c, &domain, "is_QQ")?)? {
        attr::call(c, &f, "_gcd_QQ", vec![g])
    } else if c.host.truthy(&attr::get(c, &domain, "is_ZZ")?)? {
        attr::call(c, &f, "_gcd_ZZ", vec![g])
    } else {
        attr::call(c, &ring, "dmp_inner_gcd", vec![f, g])
    }
}

fn integer_gcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, "sympy.polys.rings", "heugcd", Value::Builtin("heugcd"))?;
    let value = apply(c, &function, vec![a.value(0), a.value(1)])?;
    crate::elements::publication::result(c, value)
}

fn rational_gcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Detached mathematical elements have no source attributes or callbacks.
    // Source instances (including hosted subclasses) always run the program below.
    if match &(a.value(0)) {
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
        _ => false,
    } {
        let f = super::slim_po3_sparse::small(c, &a.value(0))?;
        let g = super::slim_po3_sparse::small(c, &a.value(1))?;
        let (h, left, right) = f.cofactors(&g).map_err(crate::ops::polys::dense::perr)?;
        return crate::elements::publication::result(
            c,
            Value::Tuple(
                [h, left, right]
                    .into_iter()
                    .map(super::slim_po3_sparse::output)
                    .collect(),
            ),
        );
    }
    let f = a.value(0);
    let g = a.value(1);
    let ring = attr::get(c, &f, "ring")?;
    let clone = attr::get(c, &ring, "clone")?;
    let ground = attr::call(c, &attr::get(c, &ring, "domain")?, "get_ring", vec![])?;
    let new_ring = base::construct(c, &clone, vec![], vec![("domain".into(), ground)])?;
    let [cf, f] = pair(c, &attr::call(c, &f, "clear_denoms", vec![])?)?;
    let [cg, g] = pair(c, &attr::call(c, &g, "clear_denoms", vec![])?)?;
    let f = attr::call(c, &f, "set_ring", vec![new_ring.clone()])?;
    let g = attr::call(c, &g, "set_ring", vec![new_ring])?;
    let [h, cff, cfg] = unpack(c, &attr::call(c, &f, "_gcd_ZZ", vec![g])?)?;
    let h = attr::call(c, &h, "set_ring", vec![ring.clone()])?;
    let leading = attr::get(c, &h, "LC")?;
    let h = attr::call(c, &h, "monic", vec![])?;
    let cff = attr::call(c, &cff, "set_ring", vec![ring.clone()])?;
    let multiply = attr::get(c, &cff, "mul_ground")?;
    let scale = attr::call(
        c,
        &attr::get(c, &ring, "domain")?,
        "quo",
        vec![leading.clone(), cf],
    )?;
    let cff = apply(c, &multiply, vec![scale])?;
    let cfg = attr::call(c, &cfg, "set_ring", vec![ring.clone()])?;
    let multiply = attr::get(c, &cfg, "mul_ground")?;
    let scale = attr::call(c, &attr::get(c, &ring, "domain")?, "quo", vec![leading, cg])?;
    let cfg = apply(c, &multiply, vec![scale])?;
    Ok(Value::Tuple(vec![h, cff, cfg]))
}
crate::register_ops! { POLYELEMENT_GCD_ZERO, POLYELEMENT_GCD_MONOM, POLYELEMENT_GCD, POLYELEMENT_GCD_QQ, POLYELEMENT_GCD_ZZ }
