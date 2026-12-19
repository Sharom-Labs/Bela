//! Puiseux ring construction, term views and calculus on shared values.
use super::{
    dense::{coef_in, perr},
    distributed::seq,
    ring_series::{PuiseuxValue, poly, rational, variable},
};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::{Arc, Mutex};
use bela_core::Error;
use bela_polys::{
    domain::Dom,
    puiseux::{PuiseuxPoly, Q},
    rings::PolyRing,
};
fn ring(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<PolyRing>> {
    super::puiseux_general14::ring(ctx, v)?
        .ok_or_else(|| Error::Type("expected a PuiseuxRing".into()).into())
}
fn receiver(ctx: &Ctx<'_>, v: &Value) -> Result<Arc<PuiseuxValue>> {
    super::puiseux_general14::value(ctx, v)?
        .ok_or_else(|| Error::Type("expected a PuiseuxPoly".into()).into())
}
fn output(p: PuiseuxPoly, source: Value) -> Value {
    Value::Puiseux(Arc::new(PuiseuxValue {
        p,
        source: Some(source),
    }))
}
fn terms(ctx: &Ctx<'_>, v: &Value, r: &Arc<PolyRing>) -> Result<PuiseuxPoly> {
    let pairs = match v {
        Value::Dict(xs) => xs.clone(),
        v => match ctx.host.items(v)? {
            Some(crate::Items::Mapping(xs)) => xs,
            _ => return Err(Error::Type("expected a dict".into()).into()),
        },
    };
    let mut terms = vec![];
    for (m, c) in pairs {
        let m = seq(ctx, &m)?
            .iter()
            .map(|x| rational(ctx, x))
            .collect::<Result<Vec<_>>>()?;
        if m.len() != r.ngens() {
            return Err(Error::InvalidArgument(format!("invalid monomial {m:?}")).into());
        }
        terms.push((m, coef_in(ctx, &c, &r.dom)?));
    }
    Ok(PuiseuxPoly::from_terms(r, terms))
}
fn qvalue(q: &Q) -> Value {
    Value::element(
        &Dom::QQ,
        bela_polys::domain::Coef::Rat(num_rational::BigRational::new(
            (*q.numer()).into(),
            (*q.denom()).into(),
        )),
    )
}
fn monom(m: &[Q]) -> Value {
    Value::Tuple(m.iter().map(qvalue).collect())
}
fn term(m: &[Q], c: &bela_polys::domain::Coef, k: &Dom) -> Value {
    Value::Tuple(vec![monom(m), Value::element(k, c.clone())])
}
fn iterator(xs: Vec<Value>) -> Value {
    let mut xs = xs.into_iter();
    Value::Iter(Arc::new(Mutex::new(Box::new(move || Ok(xs.next())))))
}
pub fn ring_repr(r: &PolyRing) -> Result<String> {
    let names = r.symbols.iter().map(|s| s.0.name()).collect::<Vec<_>>();
    let symbols = if names.len() == 1 {
        format!("({},)", names[0])
    } else {
        format!("({})", names.join(", "))
    };
    Ok(format!("PuiseuxRing({symbols}, {})", r.dom.name()))
}
/// The shared ring constructor also lets the standalone C adapter build the
/// parent needed by Puiseux method calls. Python retains its class object.
pub static RING: Op = Op::function(
    "PuiseuxRing",
    "sympy.polys.puiseux.PuiseuxRing",
    &[pos("symbols", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let args = crate::bind(
            &super::rings::RING,
            vec![a.value(0), a.value(1)],
            Vec::<(String, Value)>::new(),
        )?;
        let v = super::rings::RING.run(ctx, &args)?;
        if let Value::Tuple(xs) = v
            && let Some(parent) = xs.first()
            && let Some((r, false)) = ctx.poly_ring(parent)?
        {
            // A construction owns a fresh parent identity even when the
            // underlying polynomial-ring description was interned.
            return Ok(Value::PuiseuxRing(Arc::new((*r).clone())));
        }
        Err(Error::Type("expected a polynomial ring".into()).into())
    },
);
macro_rules! ringop{
    ($id:ident,$name:literal,[$($arg:literal),*],$body:expr)=>{pub static $id:Op=Op::method(concat!("PuiseuxRing.",$name),concat!("sympy.polys.puiseux.PuiseuxRing.",$name),"PuiseuxRing",&[pos("self",Ty::Any),$(pos($arg,Ty::Any)),*],Ty::Any,$body);};
}
ringop!(FROM_DICT, "from_dict", ["terms"], |ctx, a| {
    let source = a.value(0);
    let r = ring(ctx, &source)?;
    Ok(output(terms(ctx, &a.value(1), &r)?, source))
});
ringop!(FROM_INT, "from_int", ["n"], |ctx, a| {
    let source = a.value(0);
    let r = ring(ctx, &source)?;
    let n = ctx.host.index_integer(&a.value(1))?;
    Ok(output(
        PuiseuxPoly::ground(&r, r.dom.from_int(n.to_big())),
        source,
    ))
});
ringop!(FROM_POLY, "from_poly", ["poly"], |ctx, a| {
    let source = a.value(0);
    let _ = ring(ctx, &source)?;
    Ok(output(
        PuiseuxPoly::from_poly(&poly(ctx, &a.value(1))?),
        source,
    ))
});
ringop!(GROUND_NEW, "ground_new", ["arg"], |ctx, a| {
    let source = a.value(0);
    let r = ring(ctx, &source)?;
    Ok(output(
        PuiseuxPoly::ground(&r, coef_in(ctx, &a.value(1), &r.dom)?),
        source,
    ))
});
ringop!(DOMAIN_NEW, "domain_new", ["arg"], |ctx, a| {
    let r = ring(ctx, &a.value(0))?;
    Ok(Value::element(&r.dom, coef_in(ctx, &a.value(1), &r.dom)?))
});
ringop!(INDEX, "index", ["x"], |ctx, a| {
    let r = ring(ctx, &a.value(0))?;
    Ok(Value::int_u64(
        variable(ctx, &PuiseuxPoly::zero(&r), &a.value(1))? as u64,
    ))
});
macro_rules! polyop{
    ($id:ident,$name:literal,[$($arg:literal),*],$body:expr $(;fast $fast:expr)?)=>{pub static $id:Op=Op::method(concat!("PuiseuxPoly.",$name),concat!("sympy.polys.puiseux.PuiseuxPoly.",$name),"PuiseuxPoly",&[pos("self",Ty::Any),$(pos($arg,Ty::Any)),*],Ty::Any,$body)$(.fast(crate::series_fast!($fast)))?;};
}
pub static POLY_FROM_DICT: Op = Op::method(
    "PuiseuxPoly.from_dict",
    "sympy.polys.puiseux.PuiseuxPoly.from_dict",
    "PuiseuxPoly",
    &[
        pos("cls", Ty::Any),
        pos("terms", Ty::Any),
        pos("ring", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let source = a.value(2);
        let r = ring(ctx, &source)?;
        Ok(output(terms(ctx, &a.value(1), &r)?, source))
    },
)
.classmethod();
polyop!(TO_DICT, "to_dict", [], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(Value::Dict(
        f.p.ordered_terms_ref()
            .map(|(m, c)| (monom(m), Value::element(&f.p.ring.dom, c.clone())))
            .collect(),
    ))
};fast super::ring_series::Borrowed::View(super::ring_series::TermView::TO_DICT));
polyop!(MONOMS, "monoms", [], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(Value::List(
        f.p.ordered_terms_ref().map(|(m, _)| monom(m)).collect(),
    ))
};fast super::ring_series::Borrowed::View(super::ring_series::TermView::MONOMS));
polyop!(TERMS, "terms", [], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(Value::List(
        f.p.ordered_terms_ref()
            .map(|(m, c)| term(m, c, &f.p.ring.dom))
            .collect(),
    ))
};fast super::ring_series::Borrowed::View(super::ring_series::TermView::TERMS));
polyop!(ITERMONOMS, "itermonoms", [], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(iterator(
        f.p.ordered_terms_ref().map(|(m, _)| monom(m)).collect(),
    ))
};fast super::ring_series::Borrowed::View(super::ring_series::TermView::ITERMONOMS));
polyop!(ITERTERMS, "iterterms", [], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(iterator(
        f.p.ordered_terms_ref()
            .map(|(m, c)| term(m, c, &f.p.ring.dom))
            .collect(),
    ))
};fast super::ring_series::Borrowed::View(super::ring_series::TermView::ITERTERMS));
polyop!(AS_EXPR, "as_expr", [], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(Value::Expr(
        bela_polytools::ring_series::series::puiseux_as_expr(&f.p),
    ))
};fast super::ring_series::Borrowed::View(super::ring_series::TermView::AS_EXPR));
polyop!(DIFF, "diff", ["x"], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    let i = variable(ctx, &f.p, &a.value(1))?;
    super::puiseux_general14::derivative(ctx, &a.value(0), Arc::new(PuiseuxValue {
        p: f.p.diff(i).map_err(perr)?,
        source: f.source.clone(),
    }))
};fast super::ring_series::Borrowed::Unary{poly:|p,i,_|bela_polytools::ring_series::basic::rs_diff(p,i),puiseux:|p,i,_|p.diff(i),precision:false});
