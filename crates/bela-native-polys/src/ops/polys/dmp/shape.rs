//! Dense representation, coefficient and shape policy shared by both codecs.
use super::{apply, polynomial, value};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::dense_polynomial::DensePolynomialValue as Dense;
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::{Error, Special};
use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::{densearith as da, domain::Coef};

macro_rules! method {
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
macro_rules! coefficient {
    ($id:ident, $name:literal, $body:expr, $dup:ident, $norm:ident) => {
        method!($id, $name, |ctx: &Ctx<'_>, f: &Dense| {
            if f.lev == 0 {
                return apply(
                    ctx,
                    &super::super::dense::arith::$dup,
                    vec![f.representation(), Value::Domain(f.dom.clone())],
                );
            }
            if let Some(raw) = &f.raw_rep
                && let Some(result) = super::super::dense::mirror::tree::norms::run(
                    ctx,
                    &f.dom,
                    raw,
                    f.lev,
                    super::super::dense::mirror::tree::norms::Norm::$norm,
                )
            {
                return result;
            }
            Ok(Value::element(&f.dom, ($body)(&f.rep, f.lev, &f.dom)))
        });
    };
}
method!(LC, "LC", |_: &Ctx<'_>, f: &Dense| Ok(f.edge(true)));
method!(TC, "TC", |_: &Ctx<'_>, f: &Dense| Ok(f.edge(false)));
coefficient!(
    MAX_NORM,
    "max_norm",
    da::dmp_max_norm,
    DUP_MAX_NORM,
    Maximum
);
coefficient!(L1_NORM, "l1_norm", da::dmp_l1_norm, DUP_L1_NORM, L1);
coefficient!(
    L2_NORM_SQUARED,
    "l2_norm_squared",
    da::dmp_l2_norm_squared,
    DUP_L2_NORM_SQUARED,
    L2Squared
);

fn monomial(m: Vec<usize>) -> Value {
    Value::Tuple(m.into_iter().map(|n| Value::int_u64(n as u64)).collect())
}
/// These dictionary-based transforms move surviving coefficients unchanged;
/// newly inserted holes are domain zeros, not the original raw zero objects.
fn reindexed(
    f: &Dense,
    rep: Dmp,
    lev: usize,
    input_monomial: impl Fn(&[usize]) -> Vec<usize>,
) -> Value {
    fn project(
        f: &Dense,
        rep: &Dmp,
        prefix: &mut Vec<usize>,
        input: &impl Fn(&[usize]) -> Vec<usize>,
    ) -> Value {
        Value::List(match rep {
            Dmp::L(coefficients) => coefficients
                .iter()
                .enumerate()
                .map(|(i, coefficient)| {
                    prefix.push(coefficients.len() - 1 - i);
                    let original = if coefficient.is_zero() {
                        None
                    } else {
                        f.raw_coefficient(&input(prefix))
                    };
                    prefix.pop();
                    original.unwrap_or_else(|| Value::element(&f.dom, coefficient.clone()))
                })
                .collect(),
            Dmp::N(children) => children
                .iter()
                .enumerate()
                .map(|(i, child)| {
                    prefix.push(children.len() - 1 - i);
                    let result = project(f, child, prefix, input);
                    prefix.pop();
                    result
                })
                .collect(),
        })
    }
    let raw_rep = f.raw_rep.as_ref().map(|raw| {
        if lev == f.lev && rep == f.rep {
            raw.clone()
        } else {
            project(f, &rep, &mut Vec::new(), &input_monomial)
        }
    });
    value(Dense {
        rep,
        lev,
        dom: f.dom.clone(),
        raw_rep,
        source: None,
    })
}
fn sympy_coefficient(ctx: &Ctx<'_>, c: &Coef) -> Value {
    Value::Expr(bela_polytools::bridge::to_sympy(ctx.core, c))
}
method!(TO_TUPLE, "to_tuple", |_: &Ctx<'_>, f: &Dense| {
    fn tuples(value: Value) -> Value {
        match value {
            Value::List(values) | Value::Tuple(values) => {
                Value::Tuple(values.into_iter().map(tuples).collect())
            }
            value => value,
        }
    }
    Ok(tuples(f.representation()))
});
method!(
    TO_SYMPY_LIST,
    "to_sympy_list",
    |ctx: &Ctx<'_>, f: &Dense| {
        fn visit(ctx: &Ctx<'_>, rep: &Dmp) -> Value {
            Value::List(match rep {
                Dmp::L(values) => values.iter().map(|c| sympy_coefficient(ctx, c)).collect(),
                Dmp::N(children) => children.iter().map(|rep| visit(ctx, rep)).collect(),
            })
        }
        Ok(visit(ctx, &f.rep))
    }
);
macro_rules! dictionary {
    ($id:ident, $name:literal, $sympy:literal) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), opt("zero", Ty::Any, Lit::Bool(false))],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                let terms = if ctx.truthy(&a.value(1))? {
                    db::dmp_to_dict_zero(&f.rep, f.lev, &f.dom)
                } else {
                    db::dmp_to_dict(&f.rep, f.lev)
                };
                Ok(Value::Dict(
                    terms
                        .into_iter()
                        .map(|(m, c)| {
                            (
                                monomial(m.clone()),
                                if $sympy {
                                    sympy_coefficient(ctx, &c)
                                } else {
                                    f.raw_coefficient(&m)
                                        .unwrap_or_else(|| Value::element(&f.dom, c))
                                },
                            )
                        })
                        .collect(),
                ))
            },
        );
    };
}
dictionary!(TO_DICT, "to_dict", false);
dictionary!(TO_SYMPY_DICT, "to_sympy_dict", true);

fn all_items(f: &Dense, monoms: bool, coefficients: bool) -> Result<Value> {
    if f.lev != 0 {
        return Err(Error::Polynomial("multivariate polynomials not supported".into()).into());
    }
    let (Value::List(dense) | Value::Tuple(dense)) = f.representation() else {
        unreachable!("validated dense storage")
    };
    let terms = if dense.is_empty() {
        vec![(0, Value::element(&f.dom, f.dom.zero()))]
    } else {
        dense
            .iter()
            .enumerate()
            .map(|(i, c)| (dense.len() - 1 - i, c.clone()))
            .collect()
    };
    Ok(Value::List(
        terms
            .into_iter()
            .map(|(n, c)| {
                let m = monomial(vec![n]);
                match (monoms, coefficients) {
                    (true, true) => Value::Tuple(vec![m, c]),
                    (true, false) => m,
                    _ => c,
                }
            })
            .collect(),
    ))
}
method!(
    ALL_COEFFS,
    "all_coeffs",
    |_: &Ctx<'_>, f: &Dense| all_items(f, false, true)
);
method!(
    ALL_MONOMS,
    "all_monoms",
    |_: &Ctx<'_>, f: &Dense| all_items(f, true, false)
);
method!(ALL_TERMS, "all_terms", |_: &Ctx<'_>, f: &Dense| all_items(
    f, true, true
));
method!(DEGREE_LIST, "degree_list", |ctx: &Ctx<'_>, f: &Dense| {
    use super::super::dense::{Deg, IntoVal};
    Ok(Value::Tuple(
        db::dmp_degree_list(&f.rep, f.lev)
            .into_iter()
            .map(|d| Deg(d).val(ctx, None))
            .collect::<Result<Vec<_>>>()?,
    ))
});
method!(TOTAL_DEGREE, "total_degree", |_: &Ctx<'_>, f: &Dense| {
    let n = db::dmp_to_dict(&f.rep, f.lev)
        .into_iter()
        .map(|(m, _)| m.iter().sum::<usize>())
        .max()
        .unwrap_or(0);
    Ok(Value::int_u64(n as u64))
});
method!(
    HOMOGENEOUS_ORDER,
    "homogeneous_order",
    |ctx: &Ctx<'_>, f: &Dense| {
        if db::dmp_zero_p(&f.rep, f.lev) {
            return Ok(Value::Expr(ctx.core.special(Special::NegativeInfinity)));
        }
        let mut degrees = db::dmp_to_dict(&f.rep, f.lev)
            .into_iter()
            .map(|(m, _)| m.iter().sum::<usize>());
        let first = degrees.next().unwrap_or(0);
        Ok(if degrees.all(|n| n == first) {
            Value::int_u64(first as u64)
        } else {
            Value::None
        })
    }
);
method!(EXCLUDE, "exclude", |_: &Ctx<'_>, f: &Dense| {
    let (indices, rep, lev) = db::dmp_exclude(&f.rep, f.lev, &f.dom);
    Ok(Value::Tuple(vec![
        Value::List(
            indices
                .iter()
                .copied()
                .map(|n| Value::int_u64(n as u64))
                .collect(),
        ),
        reindexed(f, rep, lev, |output| {
            let mut input = output.to_vec();
            for &index in &indices {
                input.insert(index, 0);
            }
            input
        }),
    ]))
});
macro_rules! monomial_factor {
    ($id:ident, $name:literal, $body:expr, $multiply:expr) => {
        method!($id, $name, |_: &Ctx<'_>, f: &Dense| {
            let (m, rep) = ($body)(&f.rep, f.lev, &f.dom);
            let result = reindexed(f, rep, f.lev, |output| {
                output
                    .iter()
                    .zip(&m)
                    .map(|(a, b)| if $multiply { a * b } else { a + b })
                    .collect()
            });
            Ok(Value::Tuple(vec![monomial(m), result]))
        });
    };
}
monomial_factor!(DEFLATE, "deflate", db::dmp_deflate, true);
monomial_factor!(TERMS_GCD, "terms_gcd", db::dmp_terms_gcd, false);
