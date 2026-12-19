//! The construction of `hyper` and `meijerg` (`sympy/functions/special/
//! hyper.py`): their `TupleArg` parameters (ordered and unpolarified),
//! `__new__` with SymPy's checks, the parameter accessors, and the
//! properties the kernel's own algorithms read (`hyperexpand`, `Sum`'s
//! convergence test, `meijerint`'s `get_period`). The functions' `eval`, `fdiff` and other class
//! methods are in `crate::special_functions::hyper`; construction through
//! `Context::func` evaluates them through the special-functions hook.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use super::func_util::*;
use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node};

/// The items of a `Tuple` or `TupleArg`.
pub fn tuple_items(e: &Expr) -> &[Expr] {
    match e.node() {
        Node::Compound(Compound::Tuple | Compound::TupleArg, a) => a,
        _ => std::slice::from_ref(e),
    }
}

/// Whether `e` is a `Tuple` or `TupleArg`.
pub(crate) fn is_tuple_arg(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(Compound::Tuple | Compound::TupleArg, _)
    )
}

/// `(ap, bq, z)` of a `hyper`.
pub fn hyper_parts(a: &[Expr]) -> (&[Expr], &[Expr], &Expr) {
    (tuple_items(&a[0]), tuple_items(&a[1]), &a[2])
}

/// `(an, aother, bm, bother, z)` of a `meijerg`.
pub fn meijerg_parts(a: &[Expr]) -> [&[Expr]; 4] {
    let (p, q) = (tuple_items(&a[0]), tuple_items(&a[1]));
    fn g(t: &[Expr], i: usize) -> &[Expr] {
        t.get(i).map(tuple_items).unwrap_or(&[])
    }
    [g(p, 0), g(p, 1), g(q, 0), g(q, 1)]
}

mod rebuild;
pub(crate) use rebuild::validate_meijerg_sequences;

impl Context {
    /// `list(ordered(v))`.
    fn ordered_vec(&self, mut v: Vec<Expr>) -> Vec<Expr> {
        crate::order::ordered(&mut v);
        v
    }

    /// `_prep_tuple(v)`: `TupleArg(*[unpolarify(x) for x in v])`.
    fn prep_tuple(&self, v: &[Expr]) -> Expr {
        self.tuple_arg(v.iter().map(|x| self.unpolarify_(x)).collect())
    }

    /// `hyper(ap, bq, z, evaluate=...)`: the common parameters cancelled
    /// (when evaluating), each list ordered.
    pub fn hyper_new(&self, ap: &[Expr], bq: &[Expr], z: &Expr, evaluate: bool) -> Result<Expr> {
        self.hyper_new_flags(ap, bq, z, evaluate, true)
    }

    /// hyper.__new__ consumes its evaluate option for parameter cancellation;
    /// Function.__new__ independently uses the global evaluation setting.
    pub fn hyper_new_flags(
        &self,
        ap: &[Expr],
        bq: &[Expr],
        z: &Expr,
        cancel: bool,
        evaluate: bool,
    ) -> Result<Expr> {
        self.check_all(ap)?;
        self.check_all(bq)?;
        self.check(z)?;
        let (ap, bq) = if cancel {
            // Counter(ap) - common, Counter(bq) - common, each in ordered()
            let mut ca: Vec<Expr> = ap.to_vec();
            let mut cb: Vec<Expr> = bq.to_vec();
            let mut i = 0;
            while i < ca.len() {
                if let Some(j) = cb.iter().position(|b| *b == ca[i]) {
                    ca.remove(i);
                    cb.remove(j);
                } else {
                    i += 1;
                }
            }
            (self.ordered_multiset(ca), self.ordered_multiset(cb))
        } else {
            (self.ordered_vec(ap.to_vec()), self.ordered_vec(bq.to_vec()))
        };
        let args = vec![self.prep_tuple(&ap), self.prep_tuple(&bq), z.clone()];
        if evaluate {
            self.func(Func::Hyper, &args)
        } else {
            self.func_unevaluated(Func::Hyper, &args)
        }
    }

    /// `for k in ordered(c): extend([k]*c[k])` of a `Counter`: the distinct
    /// items ordered, each repeated.
    fn ordered_multiset(&self, v: Vec<Expr>) -> Vec<Expr> {
        let mut keys: Vec<Expr> = vec![];
        for x in &v {
            if !keys.contains(x) {
                keys.push(x.clone());
            }
        }
        let keys = self.ordered_vec(keys);
        let mut out = vec![];
        for k in keys {
            let n = v.iter().filter(|x| **x == k).count();
            out.extend(std::iter::repeat_n(k, n));
        }
        out
    }

    /// `hyper(ap, bq, z)`, evaluated.
    pub fn hyper_(&self, ap: Vec<Expr>, bq: Vec<Expr>, z: &Expr) -> Expr {
        self.hyper_new(&ap, &bq, z, true).unwrap_or_else(|error| {
            super::defer_error(error);
            self.nan()
        })
    }

    /// `meijerg(an, aother, bm, bother, z)` with SymPy's checks.
    pub fn meijerg_new(
        &self,
        an: &[Expr],
        ap: &[Expr],
        bm: &[Expr],
        bq: &[Expr],
        z: &Expr,
        evaluate: bool,
    ) -> Result<Expr> {
        for v in [an, ap, bm, bq] {
            self.check_all(v)?;
        }
        self.check(z)?;
        let tr = |p: &[Expr], q: &[Expr]| {
            let p = self.ordered_vec(p.to_vec());
            let q = self.ordered_vec(q.to_vec());
            self.tuple_arg(vec![self.prep_tuple(&p), self.prep_tuple(&q)])
        };
        let arg0 = tr(an, ap);
        let arg1 = tr(bm, bq);
        let infinite = |e: &Expr| {
            crate::traverse::post_order(std::slice::from_ref(e))
                .iter()
                .any(|x| {
                    is_oo(x) || is_neg_oo(x) || is_sp(x, crate::expr::Special::ComplexInfinity)
                })
        };
        if infinite(&arg0) || infinite(&arg1) {
            return Err(Error::InvalidArgument(
                "G-function parameters must be finite".into(),
            ));
        }
        let an = tuple_items(&tuple_items(&arg0)[0]);
        let bm = tuple_items(&tuple_items(&arg1)[0]);
        for a in an {
            for b in bm {
                let d = self.sub_(a, b);
                if is_integer_lit(&d) && facts(&d).positive() == Some(true) {
                    return Err(Error::InvalidArgument(
                        "no parameter a1, ..., an may differ from any b1, ..., bm by a positive integer"
                            .into(),
                    ));
                }
            }
        }
        let args = vec![arg0, arg1, z.clone()];
        if evaluate {
            self.func(Func::Meijerg, &args)
        } else {
            self.func_unevaluated(Func::Meijerg, &args)
        }
    }

    /// `meijerg(an, aother, bm, bother, z)`, for rewrites and derivatives.
    /// Parameters built from the user's arguments can be invalid (say
    /// infinite, as in `diff(lowergamma(zoo*x, 1), x)`): SymPy raises the
    /// constructor's `ValueError` there, so the error is deferred (raised
    /// when the result reaches the caller) and `nan` stands in.
    pub fn meijerg_(
        &self,
        an: Vec<Expr>,
        ap: Vec<Expr>,
        bm: Vec<Expr>,
        bq: Vec<Expr>,
        z: &Expr,
    ) -> Expr {
        self.meijerg_new(&an, &ap, &bm, &bq, z, true)
            .unwrap_or_else(|e| {
                crate::build::defer_error(e);
                self.special(crate::expr::Special::NaN)
            })
    }

    /// A known terminating numerator with no possibly singular lower
    /// parameter. Keep symbolic integers out of literal cancellation/order
    /// comparisons; this safe test is shared by Sum's convergence driver.
    pub fn hyper_terminates_safely(&self, ap: &[Expr], bq: &[Expr]) -> bool {
        ap.iter()
            .any(|a| facts(a).integer() == Some(true) && facts(a).nonpositive() == Some(true))
            && bq
                .iter()
                .all(|b| facts(b).integer() == Some(false) || facts(b).nonpositive() == Some(false))
    }

    /// `meijerg(...).delta`: `len(bm) + len(an) - S(len(ap) + len(bq))/2`.
    pub fn meijerg_delta(&self, e: &Expr) -> Expr {
        let [an, ao, bm, bo] = meijerg_parts(e.args());
        let p = (an.len() + ao.len() + bm.len() + bo.len()) as i64;
        let k = (bm.len() + an.len()) as i64;
        self.sub_(&self.int(k), &self.ratq(p, 2))
    }

    /// `meijerg(...).get_period()`.
    pub fn meijerg_get_period(&self, e: &Expr) -> Result<Expr> {
        let [an, ao, bm, bo] = meijerg_parts(e.args());
        // `compute(l)`: the lcm of the denominators, or None for oo
        let compute = |l: &[Expr]| -> Result<Option<num_bigint::BigInt>> {
            let mut q = num_bigint::BigInt::from(1);
            for (i, b) in l.iter().enumerate() {
                let Some(n) = b.as_number().filter(|_| is_rational_lit(b)) else {
                    return Ok(None);
                };
                for c in &l[i + 1..] {
                    let d = self.simplify(&self.sub_(b, c), Default::default())?;
                    if self.func_(Func::Mod, vec![d, self.one()]).is_zero() {
                        return Ok(None);
                    }
                }
                let (_, den) = n.as_fraction().expect("rational");
                q = num_integer::Integer::lcm(&q, &den.to_big());
            }
            Ok(Some(q))
        };
        let beta = compute(bm)?;
        let alpha = compute(an)?;
        let (p, q) = (an.len() + ao.len(), bm.len() + bo.len());
        let two_pi = self.m2(&self.int(2), &self.pi_());
        let times = |v: Option<num_bigint::BigInt>| match v {
            Some(v) => self.m2(&two_pi, &self.big(v)),
            None => self.oo(),
        };
        Ok(match p.cmp(&q) {
            std::cmp::Ordering::Equal => match (alpha, beta) {
                (Some(a), Some(b)) => times(Some(num_integer::Integer::lcm(&a, &b))),
                _ => self.oo(),
            },
            std::cmp::Ordering::Less => times(beta),
            std::cmp::Ordering::Greater => times(alpha),
        })
    }

    /// `TupleArg(*args)`.
    pub fn make_tuple_arg(&self, args: &[Expr]) -> Result<Expr> {
        self.check_all(args)?;
        Ok(self.tuple_arg(args.to_vec()))
    }
}
