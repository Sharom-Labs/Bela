//! Owned dense polynomial division, gcds, decomposition and factorization.
use super::super::dense::{dense_quotient_err, perr};
use super::{apply, convert, domain, polynomial, unify, value};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::dense_polynomial::DensePolynomialValue as Dense;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::Coef;
use bela_polys::factorization as ft;
use bela_polys::{densearith as da, densetools as dt, euclidtools as eu, sqfreetools as sq};

fn per(f: &Dense, rep: Dmp) -> Value {
    value(Dense {
        rep,
        lev: f.lev,
        dom: f.dom.clone(),
        raw_rep: None,
        source: None,
    })
}
fn pair(f: &Dense, a: Dmp, b: Dmp) -> Value {
    Value::Tuple(vec![per(f, a), per(f, b)])
}
fn univariate(f: &Dense) -> Result<&Vec<Coef>> {
    if f.lev != 0 {
        return Err(Error::InvalidArgument("univariate polynomial expected".into()).into());
    }
    Ok(f.rep.leaf())
}
fn sequence(f: &Dense, values: Vec<Dmp>) -> Value {
    Value::List(values.into_iter().map(|rep| per(f, rep)).collect())
}
fn factors(f: &Dense, values: Vec<(Dmp, usize)>) -> Value {
    Value::List(
        values
            .into_iter()
            .map(|(rep, n)| Value::Tuple(vec![per(f, rep), Value::int_u64(n as u64)]))
            .collect(),
    )
}
macro_rules! binary {
    ($id:ident, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let (f, g) = unify(ctx, &a.value(0), &a.value(1))?;
                ($body)(ctx, &f, &g)
            },
        );
    };
}
macro_rules! quotient {
    ($id:ident, $name:literal, $function:ident) => {
        binary!($id, $name, |_: &Ctx<'_>, f: &Dense, g: &Dense| {
            Ok(per(
                f,
                da::$function(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?,
            ))
        });
    };
}
quotient!(PQUO, "pquo", dmp_pquo);
quotient!(PREM, "prem", dmp_prem);
quotient!(QUO, "quo", dmp_quo);
quotient!(REM, "rem", dmp_rem);
macro_rules! exact {
    ($id:ident, $name:literal, $function:ident) => {
        binary!($id, $name, |ctx: &Ctx<'_>, f: &Dense, g: &Dense| {
            Ok(per(
                f,
                da::$function(&f.rep, &g.rep, f.lev, &f.dom)
                    .map_err(|e| dense_quotient_err(ctx, &f.rep, &g.rep, &f.dom, e))?,
            ))
        });
    };
}
exact!(PEXQUO, "pexquo", dmp_pexquo);
exact!(EXQUO, "exquo", dmp_exquo);
macro_rules! division {
    ($id:ident, $name:literal, $function:ident) => {
        binary!($id, $name, |_: &Ctx<'_>, f: &Dense, g: &Dense| {
            let (q, r) = da::$function(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
            Ok(pair(f, q, r))
        });
    };
}
division!(PDIV, "pdiv", dmp_pdiv);
division!(DIV, "div", dmp_div);
binary!(GCD, "gcd", |_: &Ctx<'_>, f: &Dense, g: &Dense| Ok(per(
    f,
    eu::dmp_gcd(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?
)));
binary!(LCM, "lcm", |_: &Ctx<'_>, f: &Dense, g: &Dense| Ok(per(
    f,
    eu::dmp_lcm(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?
)));
binary!(
    COFACTORS,
    "cofactors",
    |_: &Ctx<'_>, f: &Dense, g: &Dense| {
        let (h, a, b) = eu::dmp_inner_gcd(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
        Ok(Value::Tuple(vec![per(f, h), per(f, a), per(f, b)]))
    }
);
binary!(COMPOSE, "compose", |_: &Ctx<'_>, f: &Dense, g: &Dense| Ok(
    per(f, dt::dmp_compose(&f.rep, &g.rep, f.lev, &f.dom))
));
binary!(
    SUBRESULTANTS,
    "subresultants",
    |_: &Ctx<'_>, f: &Dense, g: &Dense| {
        let reps = if f.lev == 0 {
            eu::dup_subresultants(f.rep.leaf(), g.rep.leaf(), &f.dom)
                .map(|v| v.into_iter().map(Dmp::L).collect())
        } else {
            eu::dmp_subresultants(&f.rep, &g.rep, f.lev, &f.dom)
        }
        .map_err(perr)?;
        Ok(sequence(f, reps))
    }
);
binary!(
    HALF_GCDEX,
    "half_gcdex",
    |_: &Ctx<'_>, f: &Dense, g: &Dense| {
        let (s, h) = eu::dup_half_gcdex(univariate(f)?, univariate(g)?, &f.dom).map_err(perr)?;
        Ok(pair(f, Dmp::L(s), Dmp::L(h)))
    }
);
binary!(GCDEX, "gcdex", |_: &Ctx<'_>, f: &Dense, g: &Dense| {
    univariate(f)?;
    if !f.dom.is_field() {
        return Err(perr(bela_polys::domain::PolyError::Domain(
            "ground domain must be a field".into(),
        )));
    }
    let (s, t, h) = eu::dup_gcdex(univariate(f)?, univariate(g)?, &f.dom).map_err(perr)?;
    Ok(Value::Tuple(vec![
        per(f, Dmp::L(s)),
        per(f, Dmp::L(t)),
        per(f, Dmp::L(h)),
    ]))
});
binary!(INVERT, "invert", |_: &Ctx<'_>, f: &Dense, g: &Dense| {
    Ok(per(
        f,
        Dmp::L(eu::dup_invert(univariate(f)?, univariate(g)?, &f.dom).map_err(perr)?),
    ))
});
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
unary!(MONIC, "monic", |_: &Ctx<'_>, f: &Dense| Ok(per(
    f,
    dt::dmp_ground_monic(&f.rep, f.lev, &f.dom).map_err(perr)?
)));
unary!(CONTENT, "content", |_: &Ctx<'_>, f: &Dense| Ok(
    Value::element(&f.dom, dt::dmp_ground_content(&f.rep, f.lev, &f.dom))
));
unary!(PRIMITIVE, "primitive", |_: &Ctx<'_>, f: &Dense| {
    let (c, rep) = dt::dmp_ground_primitive(&f.rep, f.lev, &f.dom).map_err(perr)?;
    Ok(Value::Tuple(vec![Value::element(&f.dom, c), per(f, rep)]))
});
unary!(SQF_PART, "sqf_part", |_: &Ctx<'_>, f: &Dense| Ok(per(
    f,
    sq::dmp_sqf_part(&f.rep, f.lev, &f.dom).map_err(perr)?
)));
unary!(FACTOR_LIST, "factor_list", |_: &Ctx<'_>, f: &Dense| {
    let (c, fs) = ft::dmp_factor_list(&f.rep, f.lev, &f.dom).map_err(perr)?;
    Ok(Value::Tuple(vec![
        Value::element(&f.dom, c),
        factors(f, fs),
    ]))
});
unary!(
    FACTOR_LIST_INCLUDE,
    "factor_list_include",
    |_: &Ctx<'_>, f: &Dense| Ok(factors(
        f,
        ft::dmp_factor_list_include(&f.rep, f.lev, &f.dom).map_err(perr)?
    ))
);
unary!(DECOMPOSE, "decompose", |_: &Ctx<'_>, f: &Dense| {
    Ok(sequence(
        f,
        dt::dup_decompose(univariate(f)?, &f.dom)
            .map_err(perr)?
            .into_iter()
            .map(Dmp::L)
            .collect(),
    ))
});
unary!(STURM, "sturm", |_: &Ctx<'_>, f: &Dense| {
    Ok(sequence(
        f,
        bela_polys_roots::bounds::dup_sturm(univariate(f)?, &f.dom)
            .map_err(perr)?
            .into_iter()
            .map(Dmp::L)
            .collect(),
    ))
});
unary!(GFF_LIST, "gff_list", |_: &Ctx<'_>, f: &Dense| {
    Ok(factors(
        f,
        sq::dup_gff_list(univariate(f)?, &f.dom)
            .map_err(perr)?
            .into_iter()
            .map(|(rep, n)| (Dmp::L(rep), n))
            .collect(),
    ))
});
unary!(TO_BEST, "to_best", |_: &Ctx<'_>, f: &Dense| Ok(value(
    f.clone()
)));
macro_rules! convert_by {
    ($id:ident, $name:literal, $operation:ident) => {
        unary!($id, $name, |ctx: &Ctx<'_>, f: &Dense| {
            let target = apply(
                ctx,
                &super::super::domains::$operation,
                vec![Value::Domain(f.dom.clone())],
            )?;
            Ok(value(convert(f, &domain(ctx, &target)?)))
        });
    };
}
convert_by!(TO_RING, "to_ring", GET_RING);
convert_by!(TO_FIELD, "to_field", GET_FIELD);
convert_by!(TO_EXACT, "to_exact", GET_EXACT);

pub static CANCEL: Op = Op::method(
    "DMP.cancel",
    "sympy.polys.polyclasses.DMP.cancel",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("include", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |ctx, a| {
        let (f, g) = unify(ctx, &a.value(0), &a.value(1))?;
        if ctx.truthy(&a.value(2))? {
            let (p, q) = eu::dmp_cancel(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
            Ok(pair(&f, p, q))
        } else {
            let (cp, cq, p, q) =
                eu::dmp_cancel_parts(&f.rep, &g.rep, f.lev, &f.dom).map_err(perr)?;
            Ok(Value::Tuple(vec![
                Value::element(&f.dom, cp),
                Value::element(&f.dom, cq),
                per(&f, p),
                per(&f, q),
            ]))
        }
    },
);
macro_rules! squarefree_list {
    ($id:ident, $name:literal, $include:literal) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), opt("all", Ty::Any, Lit::Bool(false))],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                let all = ctx.truthy(&a.value(1))?;
                if $include {
                    return Ok(factors(
                        &f,
                        sq::dmp_sqf_list_include(&f.rep, f.lev, &f.dom, all).map_err(perr)?,
                    ));
                }
                let (c, fs) = sq::dmp_sqf_list(&f.rep, f.lev, &f.dom, all).map_err(perr)?;
                Ok(Value::Tuple(vec![
                    Value::element(&f.dom, c),
                    factors(&f, fs),
                ]))
            },
        );
    };
}
squarefree_list!(SQF_LIST, "sqf_list", false);
squarefree_list!(SQF_LIST_INCLUDE, "sqf_list_include", true);
