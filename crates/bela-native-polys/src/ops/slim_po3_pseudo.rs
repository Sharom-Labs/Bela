//! Pseudo-division over live sparse records and detached polynomial kernels.
use crate::object::{attr, slot};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Arith, Ctx, NativeError, Op, Result, Value};
use std::sync::Arc;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::{
    domain::{Coef, Dom},
    rings::SPoly,
};

macro_rules! operation {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("PolyElement.", $name),
            concat!("sympy.polys.rings.PolyElement.", $name),
            "PolyElement",
            &[
                pos("self", Ty::Any),
                pos("g", Ty::Any),
                opt("x", Ty::Any, Lit::None),
            ],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
operation!(PREM, "prem", |c, a| divide(c, a, false));
operation!(PDIV, "pdiv", |c, a| divide(c, a, true));
operation!(PQUO, "pquo", |c, a| {
    let result = quotient_remainder(c, a)?;
    slot::get_item(c, &result, &Value::int(0))
});
operation!(PEXQUO, "pexquo", |c, a| {
    let this = a.value(0);
    let source = super::slim_po3_publish::source_instance(c, &this)?;
    let result = quotient_remainder(c, a)?;
    let pair = super::slim_po3_monomials::unpack(c, &result, 2)?;
    let exact = if source {
        c.host.truthy(&attr::get(c, &pair[1], "is_zero")?)?
    } else {
        super::slim_po3_evaluate::small_snapshot(c, &pair[1])?
            .1
            .is_zero()
    };
    if exact {
        return Ok(pair[0].clone());
    }
    // Hosted exception construction retains f/g; their __str__ methods run
    // only if the exception is subsequently formatted. C needs its message
    // at the API boundary, and the detached binding already formatted it.
    let message = if source && c.host.exports_containers() {
        String::new()
    } else {
        format!(
            "{} does not divide {}",
            c.host.to_str(&a.value(1))?,
            c.host.to_str(&this)?
        )
    };
    if source {
        return Err(NativeError::Raised {
            module: "sympy.polys.rings",
            class: "ExactQuotientFailed",
            args: vec![this, a.value(1)],
            message,
        });
    }
    Err(bela_core::Error::Polynomial(format!("ExactQuotientFailed: {message}")).into())
});

fn quotient_remainder(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if super::slim_po3_publish::source_instance(c, &a.value(0))? {
        attr::call(c, &a.value(0), "pdiv", vec![a.value(1), a.value(2)])
    } else {
        detached(c, a, true)
    }
}
fn output(poly: SPoly) -> Value {
    Value::element(&Dom::Poly(poly.ring.clone()), Coef::Poly(Arc::new(poly)))
}
fn detached(c: &Ctx<'_>, a: &Args, quotient: bool) -> Result<Value> {
    let (ring, _) = super::slim_po3_evaluate::small_snapshot(c, &a.value(0))?;
    let x = a.value(2);
    let index = super::slim_po3_parents::index(
        c,
        &ring,
        (!c.host.same_object(&x, &Value::None)).then_some(&x),
    )? as usize;
    let (_, f) = super::slim_po3_evaluate::small_snapshot(c, &a.value(0))?;
    let (_, g) = super::slim_po3_evaluate::small_snapshot(c, &a.value(1))?;
    if !quotient {
        return f
            .prem_in(&g, index)
            .map(output)
            .map_err(crate::ops::polys::dense::perr);
    }
    let (q, r) = match f
        .pdiv_in(&g, index)
        .map_err(crate::ops::polys::dense::perr)?
    {
        Ok((q, r)) => (output(q), output(r)),
        Err((index, r)) => (Value::int(index as i64), output(r)),
    };
    Ok(Value::Tuple(vec![q, r]))
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, a, b)
}
fn less(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    c.host.truthy(&c.host.rich_compare("<", a, b)?)
}
fn power(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    super::slim_po3_evaluate::power(c, a, b)
}
fn divide(c: &Ctx<'_>, a: &Args, quotient: bool) -> Result<Value> {
    let f = a.value(0);
    if !super::slim_po3_publish::source_instance(c, &f)? {
        return detached(c, a, quotient);
    }
    let g = a.value(1);
    let x = attr::call(c, &attr::get(c, &f, "ring")?, "index", vec![a.value(2)])?;
    let df = attr::call(c, &f, "degree", vec![x.clone()])?;
    let dg = attr::call(c, &g, "degree", vec![x.clone()])?;
    if less(c, &dg, &Value::int(0))? {
        return Err(NativeError::Raised {
            module: "sympy.polys.rings",
            class: "ZeroDivisionError",
            args: vec![Value::str("polynomial division")],
            message: "polynomial division".into(),
        });
    }
    let mut q = x.clone();
    let mut r = f.clone();
    let mut dr = df.clone();
    if less(c, &df, &dg)? {
        return Ok(if quotient {
            Value::Tuple(vec![q, r])
        } else {
            r
        });
    }
    let mut n = binary(
        c,
        Arith::Add,
        &binary(c, Arith::Sub, &df, &dg)?,
        &Value::int(1),
    )?;
    let lc_g = attr::call(c, &g, "coeff_wrt", vec![x.clone(), dg.clone()])?;
    let xp = slot::get_item(c, &attr::get(c, &attr::get(c, &f, "ring")?, "gens")?, &x)?;
    loop {
        let lc_r = attr::call(c, &r, "coeff_wrt", vec![x.clone(), dr.clone()])?;
        let j = binary(c, Arith::Sub, &dr, &dg)?;
        n = binary(c, Arith::Sub, &n, &Value::int(1))?;
        if quotient {
            let partial = binary(c, Arith::Mul, &q, &lc_g)?;
            let term = binary(c, Arith::Mul, &lc_r, &power(c, &xp, &j)?)?;
            q = binary(c, Arith::Add, &partial, &term)?;
        }
        let product = binary(c, Arith::Mul, &r, &lc_g)?;
        let divisor = binary(c, Arith::Mul, &g, &lc_r)?;
        let divisor = binary(c, Arith::Mul, &divisor, &power(c, &xp, &j)?)?;
        r = binary(c, Arith::Sub, &product, &divisor)?;
        dr = attr::call(c, &r, "degree", vec![x.clone()])?;
        if less(c, &dr, &dg)? {
            break;
        }
    }
    let factor = power(c, &lc_g, &n)?;
    if quotient {
        q = binary(c, Arith::Mul, &q, &factor)?;
        r = binary(c, Arith::Mul, &r, &factor)?;
        Ok(Value::Tuple(vec![q, r]))
    } else {
        binary(c, Arith::Mul, &r, &factor)
    }
}
operation!(SUBRESULTANTS, "subresultants", |c, a| {
    let mut f = a.value(0);
    let mut g = a.value(1);
    if !super::slim_po3_publish::source_instance(c, &f)? {
        let (ring, _) = super::slim_po3_evaluate::small_snapshot(c, &f)?;
        let x = a.value(2);
        let index = super::slim_po3_parents::index(
            c,
            &ring,
            (!c.host.same_object(&x, &Value::None)).then_some(&x),
        )? as usize;
        let (_, f) = super::slim_po3_evaluate::small_snapshot(c, &f)?;
        let (_, g) = super::slim_po3_evaluate::small_snapshot(c, &g)?;
        let result = match f
            .subresultants_in(&g, index)
            .map_err(crate::ops::polys::dense::perr)?
        {
            Ok(values) => values.into_iter().map(output).collect(),
            Err(None) => vec![Value::int(0), Value::int(0)],
            Err(Some(f)) => vec![output(f), Value::int(1)],
        };
        return Ok(Value::List(result));
    }
    let x = attr::call(c, &attr::get(c, &f, "ring")?, "index", vec![a.value(2)])?;
    let mut n = attr::call(c, &f, "degree", vec![x.clone()])?;
    let mut m = attr::call(c, &g, "degree", vec![x.clone()])?;
    if less(c, &n, &m)? {
        std::mem::swap(&mut f, &mut g);
        std::mem::swap(&mut n, &mut m);
    }
    if c.host
        .truthy(&crate::object::compare::rich_equal(c, &f, &Value::int(0))?)?
    {
        return Ok(Value::List(vec![Value::int(0), Value::int(0)]));
    }
    if c.host
        .truthy(&crate::object::compare::rich_equal(c, &g, &Value::int(0))?)?
    {
        return Ok(Value::List(vec![f, Value::int(1)]));
    }
    let mut result = vec![f.clone(), g.clone()];
    let mut d = binary(c, Arith::Sub, &n, &m)?;
    let b = power(
        c,
        &Value::int(-1),
        &binary(c, Arith::Add, &d, &Value::int(1))?,
    )?;
    let h = attr::call(c, &f, "prem", vec![g.clone(), x.clone()])?;
    let mut h = binary(c, Arith::Mul, &h, &b)?;
    let mut lc = attr::call(c, &g, "coeff_wrt", vec![x.clone(), m.clone()])?;
    let mut scalar = power(c, &lc, &d)?;
    // The source retains every entry of S until return, although S is not
    // returned. Its negations and component lifetimes are observable.
    let mut scalars = vec![Value::int(1), scalar.clone()];
    scalar = crate::raw_ops::negate(c, &scalar)?;
    while c.host.truthy(&h)? {
        let k = attr::call(c, &h, "degree", vec![x.clone()])?;
        result.push(h.clone());
        let next_d = binary(c, Arith::Sub, &m, &k)?;
        f = g;
        g = h;
        m = k.clone();
        d = next_d;
        let negative_lc = crate::raw_ops::negate(c, &lc)?;
        let b = binary(c, Arith::Mul, &negative_lc, &power(c, &scalar, &d)?)?;
        h = attr::call(c, &f, "prem", vec![g.clone(), x.clone()])?;
        h = attr::call(c, &h, "exquo", vec![b])?;
        lc = attr::call(c, &g, "coeff_wrt", vec![x.clone(), k])?;
        if c.host
            .truthy(&c.host.rich_compare(">", &d, &Value::int(1))?)?
        {
            let p = power(c, &crate::raw_ops::negate(c, &lc)?, &d)?;
            let q = power(c, &scalar, &binary(c, Arith::Sub, &d, &Value::int(1))?)?;
            scalar = attr::call(c, &p, "exquo", vec![q])?;
        } else {
            scalar = crate::raw_ops::negate(c, &lc)?;
        }
        scalars.push(crate::raw_ops::negate(c, &scalar)?);
    }
    Ok(Value::List(result))
});
crate::register_ops! { PREM, PDIV, PQUO, PEXQUO, SUBRESULTANTS }
