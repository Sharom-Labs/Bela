//! `poly_nthroot(expr, n, max_len, prec)` from `sympy/simplify/simplify.py`:
//! a real n-th root of a sum of surds, by `nsimplify` with the surds as
//! constants, else from a root of its minimal polynomial
//! (`_nthroot_solve`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::facts;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::{Integer, Number};
use num_traits::{One, Zero};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NthrootContext {
    /// `poly_nthroot(expr, n, max_len=4, prec=15)`.
    fn poly_nthroot(&self, expr: &Expr, n: &Expr, max_len: usize, prec: i64) -> Result<Expr>;
}

impl NthrootContext for crate::Context {
    fn poly_nthroot(&self, expr: &Expr, n: &Expr, max_len: usize, prec: i64) -> Result<Expr> {
        self.check(expr)?;
        self.check(n)?;
        let p = self.pow_(expr, &self.div_(&self.one(), n));
        let Some(Number::Integer(ni)) = n.as_number() else {
            return Ok(p);
        };
        if !self.mp_is_sum_surds(expr) {
            return Ok(p);
        }
        let mut surds = vec![];
        for t in crate::order::sympy_args(expr) {
            let (x, y) = self.as_coeff_mul(&t);
            if !x.is_rational() {
                return Ok(p);
            }
            if y.is_one() {
                continue;
            }
            let ok = matches!(y.node(), Node::Pow([b, e]) if *e == self.half()
                && facts(b).integer() == Some(true));
            if !ok {
                return Ok(p);
            }
            surds.push(y);
        }
        // surds.sort(): by value
        let mut err = None;
        surds.sort_by(|a, b| {
            if a == b {
                return std::cmp::Ordering::Equal;
            }
            match self.nr_lt(a, b) {
                Ok(true) => std::cmp::Ordering::Less,
                Ok(false) => std::cmp::Ordering::Greater,
                Err(e) => {
                    err.get_or_insert(e);
                    std::cmp::Ordering::Equal
                }
            }
        });
        if let Some(e) = err {
            return Err(e);
        }
        surds.truncate(max_len);
        let opts = crate::build::simplification_options::NsimplifyOpts {
            constants: surds,
            ..Default::default()
        };
        let odd = !ni.is_even();
        if self.nr_lt(expr, &self.zero())? && odd {
            let mexpr = self.neg_(expr);
            let p = self.pow_(&mexpr, &self.div_(&self.one(), n));
            let a = self.nsimplify(&p, &opts)?;
            let res = if self.mexpand_(&self.pow_(&a, n)) == self.mexpand_(&mexpr) {
                a
            } else {
                p
            };
            return Ok(self.neg_(&res));
        }
        let a = self.nsimplify(&p, &opts)?;
        if self.mexpand_(&a) != self.mexpand_(&p)
            && self.mexpand_(&self.pow_(&a, n)) == self.mexpand_(expr)
        {
            return Ok(self.mexpand_(&a));
        }
        let Some(root) = self.nthroot_solve(expr, &ni, prec)? else {
            return Ok(p);
        };
        // The polynomial solver can split off a radical of the rational
        // content without denesting the sum. Keep the original radical in
        // that case, but keep a simplification that extracts an exact number.
        if let Node::Pow([base, exponent]) = p.node()
            && matches!(root.node(), Node::Mul(_))
        {
            let (content, primitive) = self.as_content_primitive(base, true);
            if !content.is_one() {
                let outside = self.pow_(&content, exponent);
                if outside.as_number().is_none()
                    && root == self.mul_(vec![outside, self.pow_(&primitive, exponent)])
                {
                    return Ok(p);
                }
            }
        }
        Ok(root)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NthrootContextInternal {
    /// `bool(a < b)` of two real numbers.
    fn nr_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `_nthroot_solve(p, n, prec)`: `p**(1/n)` denested through its
    /// minimal polynomial.
    fn nthroot_solve(&self, p: &Expr, n: &Integer, prec: i64) -> Result<Option<Expr>>;
}

impl NthrootContextInternal for crate::Context {
    fn nr_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        let r = self.relational(Compound::StrictLessThan, a, b)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(crate::Error::Type(
                "cannot determine truth value of Relational".into(),
            )),
        }
    }
    fn nthroot_solve(&self, p: &Expr, n: &Integer, prec: i64) -> Result<Option<Expr>> {
        let mut p = p.clone();
        // (n past a machine word was read as 0, and `0 % 2 == 0` never
        // ended; SymPy halves its Python int.)
        let mut n = n.to_big();
        while (&n % 2u32).is_zero() {
            p = self.sqrtdenest(&self.pow_(&p, &self.half()), 3)?;
            n /= 2u32;
        }
        if n.is_one() {
            return Ok(Some(p));
        }
        let ne = self.number(Number::Integer(Integer::from_big(n)));
        let pn = self.pow_(&p, &self.div_(&self.one(), &ne));
        let x = self.symbol("x");
        let Some(f) = self.mp_minimal_polynomial_sq(&p, &ne, &x)? else {
            return Ok(None);
        };
        let sols = match crate::ext::solve::solve(
            self,
            vec![f],
            true,
            vec![x.clone()],
            false,
            crate::ext::solve::SolveFlags::default(),
        ) {
            Ok(crate::ext::solve::SolveOutput::Exprs(v)) => v,
            // Without the roots, the root stays as it is.
            Ok(_) | Err(crate::Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let tol = 1.0 / 10f64.powi(prec as i32);
        for sol in sols {
            let d = self.func_(crate::expr::Func::Abs, vec![self.sub_(&sol, &pn)]);
            let v = self
                .evalf(&d, 15, &Default::default())
                .map_err(|e| crate::Error::InvalidArgument(format!("{e:?}")))?;
            let Some(num) = v.as_number() else {
                continue;
            };
            if num.to_f64() < tol {
                let sol = self.sqrtdenest(&sol, 3)?;
                if self.mexpand_(&self.pow_(&sol, &ne)) == p {
                    return Ok(Some(sol));
                }
            }
        }
        Ok(None)
    }
}
