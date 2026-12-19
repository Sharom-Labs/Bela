//! Groebner algorithms on ring elements, shared by Python and C.
use super::{
    dense::perr,
    distributed::{ints, item, monom, seq},
};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;
use bela_core::Error;
use bela_polys::{
    domain::{Coef, Dom},
    groebnertools::{self as gt, f5b as f5},
    rings::{PolyRing, SPoly},
};
fn ring(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<PolyRing>> {
    ctx.poly_ring(v)?
        .map(|(r, _)| r)
        .ok_or_else(|| Error::Type("expected a polynomial ring".into()).into())
}
fn poly(ctx: &Ctx<'_>, v: &Value) -> Result<SPoly> {
    if let Some((_, Coef::Poly(p))) = crate::elements::element_of(ctx, v)? {
        return Ok((*p).clone());
    }
    Err(Error::Attribute(format!(
        "'{}' object has no attribute 'ring'",
        ctx.host.type_name(v)
    ))
    .into())
}
fn polys(ctx: &Ctx<'_>, v: &Value, r: &Arc<PolyRing>) -> Result<Vec<SPoly>> {
    seq(ctx, v)?
        .iter()
        .map(|v| poly(ctx, v)?.set_ring(r).map_err(perr))
        .collect()
}
fn out(p: SPoly) -> Value {
    Value::element(&Dom::Poly(p.ring.clone()), Coef::Poly(Arc::new(p)))
}
fn outs(ps: Vec<SPoly>) -> Value {
    Value::List(ps.into_iter().map(out).collect())
}
fn sig(ctx: &Ctx<'_>, v: &Value) -> Result<f5::Sig> {
    Ok((
        monom(ctx, &item(ctx, v, 0)?)?,
        super::dense::usize_arg(ctx, &item(ctx, v, 1)?, "index")?,
    ))
}
fn sig_out(s: &f5::Sig) -> Value {
    Value::Tuple(vec![ints(&s.0), Value::int_u64(s.1 as u64)])
}
fn lbp(ctx: &Ctx<'_>, v: &Value) -> Result<f5::Lbp> {
    Ok(f5::Lbp {
        sig: sig(ctx, &item(ctx, v, 0)?)?,
        poly: poly(ctx, &item(ctx, v, 1)?)?,
        num: super::dense::usize_arg(ctx, &item(ctx, v, 2)?, "number")?,
    })
}
fn lbps(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<f5::Lbp>> {
    seq(ctx, v)?.iter().map(|x| lbp(ctx, x)).collect()
}
fn lbp_out(f: &f5::Lbp) -> Value {
    Value::Tuple(vec![
        sig_out(&f.sig),
        out(f.poly.clone()),
        Value::int_u64(f.num as u64),
    ])
}
fn term(ctx: &Ctx<'_>, v: &Value, k: &Dom) -> Result<f5::Term> {
    Ok((
        monom(ctx, &item(ctx, v, 0)?)?,
        super::dense::coef_in(ctx, &item(ctx, v, 1)?, k)?,
    ))
}
fn term_out(t: &f5::Term, k: &Dom) -> Value {
    Value::Tuple(vec![ints(&t.0), Value::element(k, t.1.clone())])
}
fn cp(ctx: &Ctx<'_>, v: &Value) -> Result<f5::CritPair> {
    let f = lbp(ctx, &item(ctx, v, 2)?)?;
    let g = lbp(ctx, &item(ctx, v, 5)?)?;
    Ok(f5::CritPair {
        sig_f: sig(ctx, &item(ctx, v, 0)?)?,
        um: term(ctx, &item(ctx, v, 1)?, &f.poly.ring.dom)?,
        sig_g: sig(ctx, &item(ctx, v, 3)?)?,
        vm: term(ctx, &item(ctx, v, 4)?, &g.poly.ring.dom)?,
        f,
        g,
    })
}
fn cp_out(c: &f5::CritPair) -> Value {
    Value::Tuple(vec![
        sig_out(&c.sig_f),
        term_out(&c.um, &c.f.poly.ring.dom),
        lbp_out(&c.f),
        sig_out(&c.sig_g),
        term_out(&c.vm, &c.g.poly.ring.dom),
        lbp_out(&c.g),
    ])
}
fn order_key(o: bela_polys::orderings::MonomialOrder, xs: Vec<i64>) -> Value {
    let values: Vec<Value> = xs.into_iter().map(Value::int).collect();
    if o.base() == bela_polys::orderings::MonomialOrder::Lex {
        Value::Tuple(values)
    } else {
        Value::Tuple(vec![values[0].clone(), Value::Tuple(values[1..].to_vec())])
    }
}
fn key(o: bela_polys::orderings::MonomialOrder, k: ((i64, Vec<i64>), i64)) -> Value {
    Value::Tuple(vec![
        Value::Tuple(vec![Value::int(k.0.0), order_key(o, k.0.1)]),
        Value::int(k.1),
    ])
}
macro_rules! op {
    ($id:ident,$name:literal,[$($p:literal),*],$body:expr)=>{
        pub static $id:Op=Op::function(concat!("groebnertools.",$name),concat!("sympy.polys.groebnertools.",$name),&[$(pos($p,Ty::Any)),*],Ty::Any,$body);
    };
}
op!(SIGN, "Sign", ["f"], |ctx, a| item(ctx, &a.value(0), 0));
op!(POLYN, "Polyn", ["f"], |ctx, a| item(ctx, &a.value(0), 1));
op!(NUM, "Num", ["f"], |ctx, a| item(ctx, &a.value(0), 2));
op!(SIG, "sig", ["monomial", "index"], |_, a| Ok(Value::Tuple(
    vec![a.value(0), a.value(1)]
)));
op!(
    LBP,
    "lbp",
    ["signature", "polynomial", "number"],
    |_, a| Ok(Value::Tuple(vec![a.value(0), a.value(1), a.value(2)]))
);
op!(SIG_KEY, "sig_key", ["s", "order"], |ctx, a| {
    let s = sig(ctx, &a.value(0))?;
    let o = super::domains::order_of(ctx, &a.value(1))?;
    Ok(Value::Tuple(vec![
        Value::int(-(s.1 as i64)),
        order_key(o, o.key(&s.0)),
    ]))
});
op!(SIG_CMP, "sig_cmp", ["u", "v", "order"], |ctx, a| {
    let u = sig(ctx, &a.value(0))?;
    let v = sig(ctx, &a.value(1))?;
    let o = super::domains::order_of(ctx, &a.value(2))?;
    Ok(Value::int(
        if u.1 > v.1 || (u.1 == v.1 && o.key(&u.0) < o.key(&v.0)) {
            -1
        } else {
            1
        },
    ))
});
op!(SIG_MULT, "sig_mult", ["s", "m"], |ctx, a| {
    let s = sig(ctx, &a.value(0))?;
    Ok(sig_out(&(
        gt::monomial_mul(&s.0, &monom(ctx, &a.value(1))?),
        s.1,
    )))
});
op!(LBP_KEY, "lbp_key", ["f"], |ctx, a| {
    let f = lbp(ctx, &a.value(0))?;
    Ok(key(
        f.poly.ring.order,
        f5::lbp_key(&f.poly.ring, &f.sig, f.num),
    ))
});
op!(
    CRITICAL_PAIR,
    "critical_pair",
    ["f", "g", "ring"],
    |ctx, a| Ok(cp_out(
        &f5::critical_pair(
            &lbp(ctx, &a.value(0))?,
            &lbp(ctx, &a.value(1))?,
            &*ring(ctx, &a.value(2))?
        )
        .map_err(perr)?
    ))
);
op!(CP_KEY, "cp_key", ["c", "ring"], |ctx, a| {
    let r = ring(ctx, &a.value(1))?;
    let [x, y] = f5::cp_key(&r, &cp(ctx, &a.value(0))?);
    Ok(Value::Tuple(vec![key(r.order, x), key(r.order, y)]))
});
op!(S_POLY, "s_poly", ["cp"], |ctx, a| Ok(lbp_out(&f5::s_poly(
    &cp(ctx, &a.value(0))?
))));
op!(
    REWRITABLE,
    "is_rewritable_or_comparable",
    ["sign", "num", "B"],
    |ctx, a| Ok(Value::Bool(f5::is_rewritable_or_comparable(
        &sig(ctx, &a.value(0))?,
        super::dense::usize_arg(ctx, &a.value(1), "num")?,
        &lbps(ctx, &a.value(2))?
    )))
);
op!(F5_REDUCE, "f5_reduce", ["f", "B"], |ctx, a| Ok(lbp_out(
    &f5::f5_reduce(&lbp(ctx, &a.value(0))?, &lbps(ctx, &a.value(1))?).map_err(perr)?
)));
op!(SPOLY, "spoly", ["p1", "p2", "ring"], |ctx, a| {
    let r = ring(ctx, &a.value(2))?;
    Ok(out(gt::spoly(
        &poly(ctx, &a.value(0))?.set_ring(&r).map_err(perr)?,
        &poly(ctx, &a.value(1))?.set_ring(&r).map_err(perr)?,
    )))
});
op!(RED_GROEBNER, "red_groebner", ["G", "ring"], |ctx, a| {
    let r = ring(ctx, &a.value(1))?;
    Ok(outs(
        gt::red_groebner(&polys(ctx, &a.value(0), &r)?).map_err(perr)?,
    ))
});
op!(IS_GROEBNER, "is_groebner", ["G", "ring"], |ctx, a| {
    let r = ring(ctx, &a.value(1))?;
    Ok(Value::Bool(
        gt::is_groebner(&polys(ctx, &a.value(0), &r)?).map_err(perr)?,
    ))
});
op!(IS_MINIMAL, "is_minimal", ["G", "ring"], |ctx, a| {
    let r = ring(ctx, &a.value(1))?;
    Ok(Value::Bool(gt::is_minimal(&mut polys(
        ctx,
        &a.value(0),
        &r,
    )?)))
});
op!(IS_REDUCED, "is_reduced", ["G", "ring"], |ctx, a| {
    let r = ring(ctx, &a.value(1))?;
    Ok(Value::Bool(gt::is_reduced(&mut polys(
        ctx,
        &a.value(0),
        &r,
    )?)))
});
op!(GCD, "groebner_gcd", ["f", "g"], |ctx, a| Ok(out(
    gt::groebner_gcd(&poly(ctx, &a.value(0))?, &poly(ctx, &a.value(1))?).map_err(perr)?
)));
op!(LCM, "groebner_lcm", ["f", "g"], |ctx, a| Ok(out(
    gt::groebner_lcm(&poly(ctx, &a.value(0))?, &poly(ctx, &a.value(1))?).map_err(perr)?
)));
pub static GROEBNER: Op = Op::function(
    "groebnertools.groebner",
    "sympy.polys.groebnertools.groebner",
    &[
        pos("seq", Ty::Any),
        pos("ring", Ty::Any),
        opt("method", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let r = ring(ctx, &a.value(1))?;
        let m = a.value(2);
        let name = if m.is_none() {
            bela_polys::polyconfig::string("groebner")
        } else {
            ctx.host.to_str(&m)?
        };
        Ok(outs(
            gt::groebner(
                &polys(ctx, &a.value(0), &r)?,
                &r,
                gt::Method::from_name(&name).map_err(perr)?,
            )
            .map_err(perr)?,
        ))
    },
);

op!(LBP_CMP, "lbp_cmp", ["f", "g"], |ctx, a| {
    let f = lbp(ctx, &a.value(0))?;
    let g = lbp(ctx, &a.value(1))?;
    Ok(Value::int(
        if f5::lbp_key(&f.poly.ring, &f.sig, f.num) < f5::lbp_key(&f.poly.ring, &g.sig, g.num) {
            -1
        } else {
            1
        },
    ))
});
op!(CP_CMP, "cp_cmp", ["c", "d"], |ctx, a| {
    let c = cp(ctx, &a.value(0))?;
    let d = cp(ctx, &a.value(1))?;
    Ok(Value::int(
        if f5::cp_key(&c.f.poly.ring, &c)[0] < f5::cp_key(&c.f.poly.ring, &d)[0] {
            -1
        } else {
            1
        },
    ))
});

op!(LBP_MUL_TERM, "lbp_mul_term", ["f", "cx"], |ctx, a| {
    let f = lbp(ctx, &a.value(0))?;
    let t = term(ctx, &a.value(1), &f.poly.ring.dom)?;
    Ok(lbp_out(&f5::Lbp {
        sig: (gt::monomial_mul(&f.sig.0, &t.0), f.sig.1),
        poly: f.poly.mul_term(&t.0, &t.1),
        num: f.num,
    }))
});
op!(LBP_SUB, "lbp_sub", ["f", "g"], |ctx, a| {
    let f = lbp(ctx, &a.value(0))?;
    let g = lbp(ctx, &a.value(1))?;
    let fk = f5::sig_key(&f.poly.ring, &f.sig);
    let gk = f5::sig_key(&f.poly.ring, &g.sig);
    let m = if fk < gk { &g } else { &f };
    Ok(lbp_out(&f5::Lbp {
        sig: m.sig.clone(),
        poly: f.poly.sub(&g.poly),
        num: m.num,
    }))
});

pub static MATRIX_FGLM: Op = Op::function(
    "matrix_fglm",
    "sympy.polys.fglmtools.matrix_fglm",
    &[
        pos("F", Ty::Any),
        pos("ring", Ty::Any),
        pos("O_to", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let r = ring(ctx, &a.value(1))?;
        let f = polys(ctx, &a.value(0), &r)?;
        let order = super::domains::order_of(ctx, &a.value(2))?;
        Ok(outs(gt::matrix_fglm(&f, &r, order).map_err(perr)?))
    },
);
