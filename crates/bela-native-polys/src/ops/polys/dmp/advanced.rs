//! Level-changing, algebraic-domain and structural DMP operations.
use super::super::dense::{basic, euclid, sqf, tools};
use super::{apply, domain, from_rep, polynomial, unify, value};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::dense_polynomial::DensePolynomialValue as Dense;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::domain::Dom;

fn lower(ctx: &Ctx<'_>, f: &Dense, result: Value) -> Result<Value> {
    if f.lev == 0 {
        Ok(result)
    } else {
        Ok(value(from_rep(ctx, result, f.lev - 1, f.dom.clone())?))
    }
}
fn pair(result: Value) -> (Value, Value) {
    let Value::Tuple(mut items) = result else {
        unreachable!("common dense result is a pair")
    };
    let b = items.pop().expect("second item");
    let a = items.pop().expect("first item");
    (a, b)
}
pub static RESULTANT: Op = Op::method(
    "DMP.resultant",
    "sympy.polys.polyclasses.DMP.resultant",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("includePRS", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let (f, g) = unify(ctx, &a.value(0), &a.value(1))?;
        let include = ctx.truthy(&a.value(2))?;
        let result = apply(
            ctx,
            &euclid::DMP_RESULTANT,
            vec![
                f.representation(),
                g.representation(),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
                Value::Bool(include),
            ],
        )?;
        if !include {
            return lower(ctx, &f, result);
        }
        let (result, prs) = pair(result);
        let result = lower(ctx, &f, result)?;
        let Value::List(prs) = prs else {
            unreachable!("PRS is a list")
        };
        let prs = prs
            .into_iter()
            .map(|rep| from_rep(ctx, rep, f.lev, f.dom.clone()).map(value))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Tuple(vec![result, Value::List(prs)]))
    },
);
macro_rules! unary {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any)],
            Ty::Any,
            |ctx, a| ($body)(ctx, polynomial(&a.value(0))?.as_ref()),
        );
    };
}
unary!(DISCRIMINANT, "discriminant", |ctx: &Ctx<'_>, f: &Dense| {
    let result = apply(
        ctx,
        &euclid::DMP_DISCRIMINANT,
        vec![
            f.representation(),
            Value::int_u64(f.lev as u64),
            Value::Domain(f.dom.clone()),
        ],
    )?;
    lower(ctx, f, result)
});
unary!(CLEAR_DENOMS, "clear_denoms", |ctx: &Ctx<'_>, f: &Dense| {
    let (c, rep) = pair(apply(
        ctx,
        &tools::DMP_CLEAR_DENOMS,
        vec![
            f.representation(),
            Value::int_u64(f.lev as u64),
            Value::Domain(f.dom.clone()),
        ],
    )?);
    Ok(Value::Tuple(vec![
        c,
        value(from_rep(ctx, rep, f.lev, f.dom.clone())?),
    ]))
});
unary!(LIFT, "lift", |ctx: &Ctx<'_>, f: &Dense| {
    let rep = apply(
        ctx,
        &tools::DMP_LIFT,
        vec![
            f.representation(),
            Value::int_u64(f.lev as u64),
            Value::Domain(f.dom.clone()),
        ],
    )?;
    let dom = if f.dom == Dom::ZZ_I { Dom::ZZ } else { Dom::QQ };
    Ok(value(from_rep(ctx, rep, f.lev, dom)?))
});
unary!(NORM, "norm", |ctx: &Ctx<'_>, f: &Dense| {
    let rep = apply(
        ctx,
        &sqf::DMP_NORM,
        vec![
            f.representation(),
            Value::int_u64(f.lev as u64),
            Value::Domain(f.dom.clone()),
        ],
    )?;
    Ok(value(from_rep(ctx, rep, f.lev, Dom::QQ)?))
});
unary!(SQF_NORM, "sqf_norm", |ctx: &Ctx<'_>, f: &Dense| {
    let result = apply(
        ctx,
        &sqf::DMP_SQF_NORM,
        vec![
            f.representation(),
            Value::int_u64(f.lev as u64),
            Value::Domain(f.dom.clone()),
        ],
    )?;
    let Value::Tuple(mut parts) = result else {
        unreachable!("squarefree norm has three parts")
    };
    let norm = parts.pop().expect("norm");
    let shifted = parts.pop().expect("shifted");
    let shifts = parts.pop().expect("shifts");
    Ok(Value::Tuple(vec![
        shifts,
        value(from_rep(ctx, shifted, f.lev, f.dom.clone())?),
        value(from_rep(ctx, norm, f.lev, Dom::QQ)?),
    ]))
});
fn no_generators(dom: &Dom) -> crate::NativeError {
    Error::Attribute(format!(
        "'{}' object has no attribute 'ngens'",
        Value::Domain(dom.clone())
            .builtin_type_name()
            .unwrap_or("Domain")
    ))
    .into()
}
pub static INJECT: Op = Op::method(
    "DMP.inject",
    "sympy.polys.polyclasses.DMP.inject",
    "DMP",
    &[pos("f", Ty::Any), opt("front", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let Dom::Poly(ring) = &f.dom else {
            return Err(no_generators(&f.dom));
        };
        let (rep, lev) = pair(apply(
            ctx,
            &basic::DMP_INJECT,
            vec![
                f.representation(),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
                a.value(1),
            ],
        )?);
        let lev = ctx.index(&lev, "lev")? as usize;
        Ok(value(from_rep(ctx, rep, lev, ring.dom.clone())?))
    },
);
pub static EJECT: Op = Op::method(
    "DMP.eject",
    "sympy.polys.polyclasses.DMP.eject",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("dom", Ty::Any),
        opt("front", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let dom = domain(ctx, &a.value(1))?;
        let Dom::Poly(ring) = &dom else {
            return Err(no_generators(&dom));
        };
        if ring.ngens() > f.lev {
            return Err(Error::InvalidArgument("can't eject every generator".into()).into());
        }
        let rep = apply(
            ctx,
            &basic::DMP_EJECT,
            vec![
                f.representation(),
                Value::int_u64(f.lev as u64),
                Value::Domain(dom.clone()),
                a.value(2),
            ],
        )?;
        Ok(value(from_rep(ctx, rep, f.lev - ring.ngens(), dom)?))
    },
);
pub static HOMOGENIZE: Op = Op::method(
    "DMP.homogenize",
    "sympy.polys.polyclasses.DMP.homogenize",
    "DMP",
    &[pos("f", Ty::Any), pos("s", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let s = super::calculus::integer(ctx, &a.value(1))?;
        let terms = apply(
            ctx,
            &basic::DMP_LIST_TERMS,
            vec![
                f.representation(),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
            ],
        )?;
        let Value::List(terms) = terms else {
            unreachable!("dense terms are a list")
        };
        let mut parsed = vec![];
        let mut total = 0i64;
        for term in terms {
            let (m, c) = pair(term);
            let Value::Tuple(m) = m else {
                unreachable!("a monomial is a tuple")
            };
            let m = m
                .iter()
                .map(|v| ctx.index(v, "monomial"))
                .collect::<Result<Vec<_>>>()?;
            total = total.max(m.iter().sum());
            parsed.push((m, c));
        }
        let count = f.lev + 1;
        let append = s == count as i64;
        let index = if s < 0 { s + count as i64 } else { s };
        if !append && !(0..count as i64).contains(&index) {
            return Err(Error::Index("list index out of range".into()).into());
        }
        let mut terms = vec![];
        for (mut monomial, c) in parsed {
            let difference = total - monomial.iter().sum::<i64>();
            if append {
                monomial.push(difference);
            } else {
                monomial[index as usize] += difference;
            }
            terms.push((
                Value::Tuple(monomial.into_iter().map(Value::int).collect()),
                c,
            ));
        }
        let lev = f.lev + usize::from(append);
        let rep = apply(
            ctx,
            &basic::DMP_FROM_DICT,
            vec![
                Value::Dict(terms),
                Value::int_u64(lev as u64),
                Value::Domain(f.dom.clone()),
            ],
        )?;
        Ok(value(from_rep(ctx, rep, lev, f.dom.clone())?))
    },
);
