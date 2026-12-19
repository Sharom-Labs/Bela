//! `sympy.ntheory.residue_ntheory`'s `sqrt_mod_iter` (SymPy's lazy
//! generator) and `polynomial_congruence`, over `bela_ntheory`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, Zero};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
use bela_ntheory::residue as nr;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::{Coef, Dom};

use super::generate::lazy;
use super::{as_int, int_val, ints, value_error};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

pub static SQRT_MOD_ITER: Op = Op::function(
    "sqrt_mod_iter",
    "sympy.ntheory.residue_ntheory.sqrt_mod_iter",
    &[
        pos("a", Ty::Any),
        pos("p", Ty::Any),
        opt("domain", Ty::Any, Lit::Name("int")),
    ],
    Ty::Any,
    |_, a| {
        let (x, p, domain) = (a.value(0), a.value(1), a.value(2));
        let mut roots: Option<Src> = None;
        Ok(lazy(move |ctx| {
            if roots.is_none() {
                // `a, p = as_int(a), abs(as_int(p))`
                let x = as_int(ctx, &x)?;
                let p = as_int(ctx, &p)?.abs();
                if p.is_zero() {
                    return Err(NativeError::Core(Error::ZeroDivision(
                        "division by zero".into(),
                    )));
                }
                roots = Some(
                    bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || {
                        sqrt_roots(&x, &p)
                    }),
                );
            }
            let next = roots.as_mut().expect("set above").next();
            let Some(mut r) = next else {
                return Ok(None);
            };
            let r = int_val(r.pop().unwrap_or_default());
            // `domain(r)`
            if ctx.host.is_builtin(&domain, "int") {
                return Ok(Some(r));
            }
            ctx.host.call(&domain, vec![r]).map(Some)
        }))
    },
);

pub static POLYNOMIAL_CONGRUENCE: Op = Op::function(
    "polynomial_congruence",
    "sympy.ntheory.residue_ntheory.polynomial_congruence",
    &[pos("expr", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    polynomial_congruence,
);

/// `_valid_expr(expr)`: the integer coefficients of a univariate
/// polynomial, leading first.
fn valid_expr(ctx: &Ctx<'_>, expr: &Value) -> Result<Vec<BigInt>> {
    let Value::Expr(e) = expr else {
        return Err(NativeError::Core(Error::Attribute(format!(
            "'{}' object has no attribute 'is_polynomial'",
            ctx.host.type_name(expr)
        ))));
    };
    let args = crate::bind::bind(
        crate::ops::n7_calls::is_polynomial(),
        vec![Value::Expr(e.clone())],
        Vec::<(&str, Value)>::new(),
    )?;
    if !ctx.truthy(&crate::ops::n7_calls::is_polynomial().run(ctx, &args)?)? {
        return Err(value_error("The expression should be a polynomial"));
    }
    let op = crate::ops::n7_calls::poly_new();
    let args = crate::bind::bind(
        op,
        vec![Value::str("Poly"), expr.clone()],
        Vec::<(&str, Value)>::new(),
    )?;
    let p = op.run(ctx, &args)?;
    let __n16_source_91 = p;
    let Some(p) = bela_native_poly_values::models::transport::poly(&__n16_source_91) else {
        return Err(value_error("The expression should be a polynomial"));
    };
    if p.poly.gens.len() != 1 {
        return Err(value_error("The expression should be univariate"));
    }
    if p.poly.dom != Dom::ZZ {
        return Err(value_error(
            "The expression should should have integer coefficients",
        ));
    }
    let Dmp::L(cs) = &p.poly.rep else {
        return Err(value_error("The expression should be univariate"));
    };
    if cs.is_empty() {
        return Ok(vec![BigInt::zero()]);
    }
    Ok(cs
        .iter()
        .map(|c| match c {
            Coef::Int(i) => i.clone(),
            _ => BigInt::zero(),
        })
        .collect())
}

fn polynomial_congruence(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let coefficients = valid_expr(ctx, &a.value(0))?;
    let m = a.value(1);
    // `[num % m for num in coefficients]` (SymPy `Integer`s).
    let cs: Vec<Value> = match &m {
        Value::Int(mm) if !mm.is_zero() => {
            let mm = mm.to_big();
            coefficients
                .iter()
                .map(|c| {
                    Value::Expr(
                        ctx.core
                            .integer(bela_core::Integer::from_big(c.mod_floor(&mm))),
                    )
                })
                .collect()
        }
        _ => coefficients
            .iter()
            .map(|c| {
                let c = Value::Expr(ctx.core.integer(bela_core::Integer::from_big(c.clone())));
                ctx.host.rem(ctx.core, &c, &m)
            })
            .collect::<Result<_>>()?,
    };
    let call = |op: &'static Op, args: Vec<Value>| -> Result<Value> {
        let b = crate::bind::bind(op, args, Vec::<(&str, Value)>::new())?;
        op.run(ctx, &b)
    };
    let rank = cs.len();
    if rank == 3 {
        let mut args = cs.clone();
        args.push(m);
        return call(&super::QUADRATIC_CONGRUENCE, args);
    }
    if rank == 2 {
        let mut args = vec![Value::int(0)];
        args.extend(cs.iter().cloned());
        args.push(m);
        return call(&super::QUADRATIC_CONGRUENCE, args);
    }
    let ints_of = cs
        .iter()
        .map(|c| as_int(ctx, c))
        .collect::<Result<Vec<_>>>()?;
    let last = ints_of.last().cloned().unwrap_or_default();
    let sum: BigInt = ints_of.iter().sum();
    if ints_of[0].is_one() && BigInt::one() + &last == sum {
        let neg = Value::Expr(ctx.core.integer(bela_core::Integer::from_big(-last)));
        return call(
            &super::NTHROOT_MOD,
            vec![neg, Value::int(rank as i64 - 1), m, Value::Bool(true)],
        );
    }
    // `gf_csolve(coefficients, m)`
    let m = as_int(ctx, &m)?;
    Ok(ints(
        bela_native_ntheory_support::factor_hooks::with_factor_cache(ctx, || {
            nr::csolve(&ints_of, &m)
        }),
    ))
}

/// A lazy sequence of root tuples.
type Src = Box<dyn Iterator<Item = Vec<BigInt>> + Send>;

/// `x for rx in res for x in range(rx*mult, bound, step)` or a list.
fn part_iter(part: nr::SqrtPart) -> Src {
    match part {
        nr::SqrtPart::List(v) => Box::new(v.into_iter().map(|x| vec![x])),
        nr::SqrtPart::Prog {
            res,
            mult,
            step,
            bound,
        } => Box::new(res.into_iter().flat_map(move |rx| {
            let (step, bound) = (step.clone(), bound.clone());
            let mut x = rx * &mult;
            std::iter::from_fn(move || {
                if x >= bound {
                    return None;
                }
                let y = x.clone();
                x += &step;
                Some(vec![y])
            })
        })),
    }
}

/// SymPy's `_iproduct2`: the pairs of two (possibly unbounded) sequences
/// along the antidiagonals, items concatenated.
struct IProduct2 {
    it1: Src,
    it2: Src,
    e1: Vec<Vec<BigInt>>,
    e2: Vec<Vec<BigInt>>,
    n: usize,
    m: usize,
    started: bool,
}

impl IProduct2 {
    fn new(it1: Src, it2: Src) -> Self {
        IProduct2 {
            it1,
            it2,
            e1: vec![],
            e2: vec![],
            n: 0,
            m: 0,
            started: false,
        }
    }

    fn append(&mut self) {
        if let Some(x) = self.it1.next() {
            self.e1.push(x);
        }
        if let Some(x) = self.it2.next() {
            self.e2.push(x);
        }
    }
}

impl Iterator for IProduct2 {
    type Item = Vec<BigInt>;
    fn next(&mut self) -> Option<Vec<BigInt>> {
        if !self.started {
            self.started = true;
            self.append();
            self.m = (self.n + 1).saturating_sub(self.e1.len());
        }
        loop {
            if self.n > self.e1.len() + self.e2.len() {
                return None;
            }
            // `for m in range(n - len(elems1) + 1, len(elems2))`
            if self.m < self.e2.len() {
                let m = self.m;
                self.m += 1;
                let mut item = self.e1[self.n - m].clone();
                item.extend(self.e2[m].iter().cloned());
                return Some(item);
            }
            self.n += 1;
            self.append();
            self.m = (self.n + 1).saturating_sub(self.e1.len());
        }
    }
}

/// `iproduct(*iterables)` of two or more sequences.
fn iproduct(mut parts: Vec<Src>) -> Src {
    if parts.len() == 1 {
        return parts.pop().expect("one");
    }
    let first = parts.remove(0);
    let rest = iproduct(parts);
    Box::new(IProduct2::new(first, rest))
}

/// `itertools.product(*lists)`.
fn product(parts: Vec<Vec<Vec<BigInt>>>) -> Src {
    let mut idx = vec![0usize; parts.len()];
    let mut done = parts.iter().any(Vec::is_empty);
    Box::new(std::iter::from_fn(move || {
        if done {
            return None;
        }
        let item: Vec<BigInt> = idx
            .iter()
            .zip(&parts)
            .flat_map(|(&i, p)| p[i].iter().cloned())
            .collect();
        // Advance the last index first.
        let mut k = parts.len();
        loop {
            if k == 0 {
                done = true;
                break;
            }
            k -= 1;
            idx[k] += 1;
            if idx[k] < parts[k].len() {
                break;
            }
            idx[k] = 0;
        }
        Some(item)
    }))
}

/// The roots of `sqrt_mod_iter(a, p)`, lazily, in SymPy's order.
fn sqrt_roots(x: &BigInt, p: &BigInt) -> Src {
    let Some((parts, diag)) = nr::sqrt_mod_parts(x, p) else {
        return Box::new(std::iter::empty());
    };
    if parts.len() == 1 {
        let (_, part) = parts.into_iter().next().expect("one");
        return part_iter(part);
    }
    let ms: Vec<BigInt> = parts.iter().map(|(m, _)| m.clone()).collect();
    let (mm, e, s) = bela_ntheory::modular::crt1(&ms);
    let tuples = if diag {
        iproduct(parts.into_iter().map(|(_, p)| part_iter(p)).collect())
    } else {
        product(
            parts
                .into_iter()
                .map(|(_, p)| part_iter(p).collect())
                .collect(),
        )
    };
    Box::new(tuples.map(move |vx| vec![bela_ntheory::modular::crt2(&ms, &vx, &mm, &e, &s)]))
}
