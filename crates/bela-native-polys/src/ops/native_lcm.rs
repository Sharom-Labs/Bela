//! Variadic exact lcm of integers, rational numbers and polynomials.
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed};
use bela_core::assume::{Fact, ask};
use bela_core::traverse::has_where;
use bela_core::{Error, Expr, Integer, Node, Number};
use bela_polys::{densearith, densebasic, densetools, domain::Dom, euclidtools};
use bela_polytools::prelude::*;

use super::polynomial::{Floor, POLYNOMIAL, Polynomial};
use crate::op::{Ty, varargs};
use crate::{Args, Ctx, Op, Result, Value};

pub static LCM: Op = Op::function(
    "native.lcm",
    "sympy_bela.lcm",
    &[varargs("values", Ty::Basic)],
    Ty::Any,
    common_multiple,
)
.native_construction()
.source_documentation(Some(
    "Least common multiple of exact integers, fractions or polynomials (1 for no arguments). Polynomial views keep their variable union and widen the coefficient ring as needed.",
));

// Upper bound before expansion or construction of a dense polynomial.
// Only called once the shape is known to be polynomial syntax.
fn degree_bound(expr: &Expr) -> u64 {
    match expr.node() {
        Node::Symbol(_) => 1,
        Node::Add(terms) => terms.iter().map(degree_bound).max().unwrap_or(0),
        Node::Mul(factors) => factors
            .iter()
            .map(degree_bound)
            .fold(0, u64::saturating_add),
        Node::Pow([base, exponent]) => {
            let power = exponent
                .as_number()
                .and_then(Number::as_integer)
                .and_then(Integer::to_i64);
            degree_bound(base).saturating_mul(power.map_or(u64::MAX, |n| n as u64))
        }
        _ => 0,
    }
}

fn common_multiple(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = a.varargs_exprs(c)?;
    let cx = c.core;
    cx.check_all(&xs)?;
    let has_view = a.varargs.iter().any(|v| POLYNOMIAL.get(v).is_some());
    let rational = |x: &Expr| x.as_number().and_then(Number::to_big_rational);
    if !has_view {
        if xs
            .iter()
            .all(|x| x.as_number().and_then(Number::as_integer).is_some())
        {
            let mut result = Integer::ONE;
            for x in &xs {
                let n = x.as_number().and_then(Number::as_integer).unwrap();
                if n.is_zero() {
                    return Ok(Value::Expr(cx.zero()));
                }
                result = result.div_mod_floor(&result.gcd(n)).0.mul(&n.abs());
            }
            return Ok(Value::Expr(cx.integer(result)));
        }
        if let Some(xs) = xs.iter().map(rational).collect::<Option<Vec<_>>>() {
            // Intersection of the cyclic subgroups x*Z of Q. Seed with
            // the first term: Z is not the identity for this intersection.
            let mut xs = xs.into_iter();
            let initial = xs.next().map_or_else(BigRational::one, |x| x.abs());
            let result = xs.fold(initial, |u, v| {
                BigRational::new(u.numer().lcm(v.numer()), u.denom().gcd(v.denom()))
            });
            return Ok(Value::Expr(cx.number(Number::from_big_rational(result))));
        }
    }

    let invalid = || {
        Error::InvalidArgument("expected exact rational numbers or polynomials over Z or Q".into())
    };
    let mut floor = Floor::Integers;
    let gens = if has_view {
        let mut gens = Vec::new();
        for (expression, value) in xs.iter().zip(&a.varargs) {
            let vars = if let Some(view) = POLYNOMIAL.get(value) {
                floor = floor.join(view.floor);
                view.variables.to_vec()
            } else {
                cx.free_symbols_sorted(expression)
            };
            for var in vars {
                if !gens.contains(&var) {
                    gens.push(var);
                }
            }
        }
        gens
    } else {
        cx.free_symbols_sorted(&cx.tuple(&xs)?)
    };
    if gens.is_empty()
        || gens.iter().any(|x| ask(x, Fact::Commutative) != Some(true))
        || xs.iter().any(|x| {
            // Reject non-rational leaves/functions before expansion can erase
            // anything, for example a hole in (1/x)**0.
            has_where(x, |t| match t.node() {
                Node::Add(_) | Node::Mul(_) | Node::Symbol(_) => false,
                Node::Pow([_, exponent]) => !exponent
                    .as_number()
                    .and_then(Number::as_integer)
                    .is_some_and(|n| !n.is_negative()),
                _ => !matches!(
                    t.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ),
            })
        })
    {
        return Err(invalid().into());
    }
    // This is an upper bound on the degree of every intermediate product
    // in the LCM fold, not just on each input's degree.
    const DENSE_DEGREE_LIMIT: u64 = 16_384;
    if xs.iter().map(degree_bound).fold(0, u64::saturating_add) > DENSE_DEGREE_LIMIT {
        return Err(Error::Overflow("polynomial lcm exceeds the dense degree limit".into()).into());
    }
    let mut polys = cx.parallel_polys(&xs, &gens)?.ok_or_else(invalid)?;
    if polys.first().is_some_and(|p| p.dom == Dom::ZZ) && floor == Floor::Rationals {
        for p in &mut polys {
            *p = cx.poly_set_domain(p, &Dom::QQ)?;
        }
    }
    let [first, rest @ ..] = polys.as_slice() else {
        return Err(invalid().into());
    };
    if !matches!(&first.dom, Dom::ZZ | Dom::QQ) {
        return Err(invalid().into());
    }
    let level = gens.len() - 1;
    let dom = &first.dom;
    let failed = |err: bela_polys::domain::PolyError| Error::InvalidArgument(err.to_string());
    let rep = rest
        .iter()
        .try_fold(first.rep.clone(), |acc, p| {
            euclidtools::dmp_lcm(&acc, &p.rep, level, dom)
        })
        .map_err(failed)?;
    let rep = if *dom == Dom::QQ {
        densetools::dmp_ground_monic(&rep, level, dom).map_err(failed)?
    } else {
        // The multivariate ring kernel may return a negative associate.
        let unit = dom.canonical_unit(&densebasic::dmp_ground_lc(&rep, level, dom));
        densearith::dmp_mul_ground(&rep, &unit, level, dom)
    };
    let expression = cx.poly_as_expr(&cx.poly_with(rep, gens.clone(), dom.clone()));
    if has_view {
        let floor = if *dom == Dom::QQ {
            Floor::Rationals
        } else {
            Floor::Integers
        };
        Ok(Polynomial {
            expression,
            variables: gens.into(),
            floor,
        }
        .value())
    } else {
        Ok(Value::Expr(expression))
    }
}

crate::register_ops! { LCM }
