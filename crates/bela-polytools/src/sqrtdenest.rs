//! `sqrtdenest` from `sympy/simplify/sqrtdenest.py`: denesting square
//! roots with the algorithms of Borodin, Fagin, Hopcroft and Tompa
//! (`_denester`), of `_sqrtdenest_rec` for three or more surds,
//! `sqrt_biquadratic_denest`, and the numeric and symbolic quick cases.
//!
//! Every Python operator is rebuilt as the binary operation it is, so
//! that the intermediate evaluations are SymPy's.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::{Fact, facts};
use crate::error::Error;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::order::{sort_key, sympy_args};

/// A mutable `av0 = [a, b, r, d2]` of `_sqrtdenest1`/`_denester`.
type Av0 = [Option<Expr>; 4];

/// `(d, f)` of `_denester`.
type Denested = (Option<Expr>, Option<Vec<u8>>);

use crate::build::sqrtdenest::{
    is_algebraic, is_atom, is_integer_number, is_rational, is_sqrt, sqrt_depth,
};

/// `_subsets(n)`.
fn subsets(n: usize) -> Vec<Vec<u8>> {
    match n {
        1 => vec![vec![1]],
        2 => vec![vec![1, 0], vec![0, 1], vec![1, 1]],
        3 => vec![
            vec![1, 0, 0],
            vec![0, 1, 0],
            vec![1, 1, 0],
            vec![0, 0, 1],
            vec![1, 0, 1],
            vec![0, 1, 1],
            vec![1, 1, 1],
        ],
        _ => {
            let b = subsets(n - 1);
            let mut a: Vec<Vec<u8>> = b
                .iter()
                .map(|x| {
                    let mut x = x.clone();
                    x.push(0);
                    x
                })
                .collect();
            let mut mid = vec![0; n - 1];
            mid.push(1);
            a.push(mid);
            a.extend(b.into_iter().map(|mut x| {
                x.push(1);
                x
            }));
            a
        }
    }
}

/// Python's truth value of an expression: `False` only for a zero number.
fn truthy(e: &Expr) -> bool {
    !e.as_number().is_some_and(Number::is_zero)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SqrtdenestContext {
    /// `poly_sqrtdenest(expr, max_iter)`.
    fn poly_sqrtdenest(&self, expr: &Expr, max_iter: usize) -> Result<Expr>;
    /// `_sqrt_match(p)`: `[a, b, r]` with `p = a + b*sqrt(r)`, or empty.
    fn poly_sqrt_match(&self, p: &Expr) -> Result<Vec<Expr>>;
    /// `_sqrt_numeric_denest(a, b, r, d2)`.
    fn poly_sqrt_numeric_denest(&self, a: &Expr, b: &Expr, r: &Expr, d2: &Expr) -> Option<Expr>;
    /// `poly_sqrt_biquadratic_denest(expr, a, b, r, d2)`.
    fn poly_sqrt_biquadratic_denest(
        &self,
        expr: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> Result<Option<Expr>>;
}

impl SqrtdenestContext for crate::Context {
    fn poly_sqrtdenest(&self, expr: &Expr, max_iter: usize) -> Result<Expr> {
        self.check(expr)?;
        let mut expr = self.expand_mul_deep(expr);
        for _ in 0..max_iter {
            let z = self.sqrtdenest0(&expr)?;
            if expr == z {
                return Ok(expr);
            }
            expr = z;
        }
        Ok(expr)
    }
    fn poly_sqrt_match(&self, p: &Expr) -> Result<Vec<Expr>> {
        let p = self.mexpand_(p);
        if p.as_number().is_some() {
            return Ok(vec![p, self.zero(), self.zero()]);
        }
        if let Node::Add(_) = p.node() {
            let mut pargs = sympy_args(&p);
            pargs.sort_by_key(sort_key);
            let all_sq = pargs.iter().all(|x| {
                let s = self.sd_sq(x);
                is_rational(&s) && facts(&s).positive() == Some(true)
            });
            if all_sq {
                let (r, b, a) = bela_core::ext::simplify_residual::split_surds(self, &p)?;
                return Ok(vec![a, b, r]);
            }
            let mut v: Vec<(i64, Expr, usize)> = pargs
                .iter()
                .enumerate()
                .map(|(i, x)| (sqrt_depth(x), x.clone(), i))
                .collect();
            // max(v, key=default_sort_key): by depth, then the argument.
            let key = |t: &(i64, Expr, usize)| {
                crate::order::iterable_key(
                    "tuple",
                    vec![
                        sort_key(&self.int(t.0)),
                        sort_key(&t.1),
                        sort_key(&self.int(t.2 as i64)),
                    ],
                )
            };
            let mut best = 0;
            for j in 1..v.len() {
                if key(&v[j]) > key(&v[best]) {
                    best = j;
                }
            }
            let (depth, _, i) = v[best].clone();
            if depth == 0 {
                return Ok(vec![]);
            }
            let mut r = pargs.remove(i);
            v.remove(i);
            let mut b = self.one();
            if let Node::Mul(_) = r.node() {
                let (mut bv, mut rv) = (vec![], vec![]);
                for x in sympy_args(&r) {
                    if sqrt_depth(&x) < depth {
                        bv.push(x);
                    } else {
                        rv.push(x);
                    }
                }
                b = self.mul_from_args(bv);
                r = self.mul_from_args(rv);
            }
            let mut a1 = vec![];
            let mut b1 = vec![b];
            for (d, x1, _) in &v {
                if *d < depth {
                    a1.push(x1.clone());
                } else if *x1 == r {
                    b1.push(self.one());
                } else if let Node::Mul(_) = x1.node() {
                    let mut x1args = sympy_args(x1);
                    if let Some(k) = x1args.iter().position(|y| *y == r) {
                        x1args.remove(k);
                        b1.push(self.mul_(x1args));
                    } else {
                        a1.push(x1.clone());
                    }
                } else {
                    a1.push(x1.clone());
                }
            }
            let a = self.add_(a1);
            let b = self.add_(b1);
            return Ok(vec![a, b, self.sd_sq(&r)]);
        }
        let (b, r) = self.as_coeff_mul(&p);
        if is_sqrt(&r) {
            return Ok(vec![self.zero(), b.expr(self), self.sd_sq(&r)]);
        }
        Ok(vec![])
    }
    fn poly_sqrt_numeric_denest(&self, a: &Expr, b: &Expr, r: &Expr, d2: &Expr) -> Option<Expr> {
        let d = self.sd_sqrt(d2);
        let s = self.sd_a2(a, &d);
        // With symbols the two roots below multiply to `abs(b)*sqrt(r)`, and
        // not to its negative, only where neither radicand is negative.
        let nonnegative = |e: &Expr| facts(e).nonnegative() == Some(true);
        if [a, b, r].iter().any(|e| !self.free_symbols(e).is_empty())
            && !(nonnegative(&s)
                && nonnegative(&self.sub_(a, &d))
                && nonnegative(r)
                && facts(b).real() == Some(true))
        {
            return None;
        }
        if sqrt_depth(&s) < sqrt_depth(r) + 1 || is_rational(&self.sd_sq(&s)) {
            let mut s1 = self.func_(Func::Sign, vec![s.clone()]);
            let mut s2 = self.func_(Func::Sign, vec![b.clone()]);
            let m1 = self.int(-1);
            if s1 == s2 && s2 == m1 {
                s1 = self.one();
                s2 = self.one();
            }
            let t = self.sd_a2(
                &self.sd_m2(&s1, &self.sd_sqrt(&self.sd_a2(a, &d))),
                &self.sd_m2(&s2, &self.sd_sqrt(&self.sub_(a, &d))),
            );
            let res = self.div_(&self.sd_m2(&t, &self.sd_sqrt(&self.int(2))), &self.int(2));
            return Some(self.expand_(&res));
        }
        None
    }
    fn poly_sqrt_biquadratic_denest(
        &self,
        expr: &Expr,
        a: &Expr,
        b: &Expr,
        r: &Expr,
        d2: &Expr,
    ) -> Result<Option<Expr>> {
        let zero = self.zero();
        if self.sd_le(r, &zero)? || self.sd_lt(d2, &zero)? || !truthy(b) {
            return Ok(None);
        }
        // `expr.base`: only a power has one.
        if !matches!(expr.node(), Node::Pow(_)) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'base'",
                crate::order::class_name(expr)
            )));
        }
        if sqrt_depth(&expr.args()[0]) < 2 {
            return Ok(None);
        }
        for x in [a, b, r] {
            for y in sympy_args(x) {
                let y2 = self.sd_sq(&y);
                if !is_integer_number(&y2) || facts(&y2).positive() != Some(true) {
                    return Ok(None);
                }
            }
        }
        let sqd = self.mexpand_(&self.poly_sqrtdenest(
            &self.sd_sqrt(&bela_core::ext::simplify_residual::radsimp(
                self, d2, true, 4,
            )?),
            3,
        )?);
        if sqrt_depth(&sqd) > 1 {
            return Ok(None);
        }
        let two = self.int(2);
        let ha = self.div_(a, &two);
        let hs = self.div_(&sqd, &two);
        let x1 = self.sd_a2(&ha, &hs);
        let x2 = self.sub_(&ha, &hs);
        for x in [x1, x2] {
            let big_a = self.poly_sqrtdenest(&self.sd_sqrt(&x), 3)?;
            if sqrt_depth(&big_a) > 1 {
                continue;
            }
            let (bn, bd) = bela_core::ext::simplify_residual::rad_rationalize(
                self,
                b,
                &self.mexpand_(&self.sd_m2(&two, &big_a)),
            )?;
            let big_b = self.div_(&bn, &bd);
            let mut z = self.sd_a2(&big_a, &self.sd_m2(&big_b, &self.sd_sqrt(r)));
            if self.sd_lt(&z, &zero)? {
                z = self.neg_(&z);
            }
            return Ok(Some(self.mexpand_(&z)));
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SqrtdenestContextInternal {
    fn sd_sqrt(&self, e: &Expr) -> Expr;
    fn sd_m2(&self, a: &Expr, b: &Expr) -> Expr;
    fn sd_a2(&self, a: &Expr, b: &Expr) -> Expr;
    fn sd_sq(&self, a: &Expr) -> Expr;
    /// `Mul._from_args(args)`.
    fn mul_from_args(&self, args: Vec<Expr>) -> Expr;
    /// `bool(a OP b)` for a comparison, raising SymPy's `TypeError` when
    /// it can't be decided.
    fn sd_truth(&self, k: Compound, a: &Expr, b: &Expr) -> Result<bool>;
    fn sd_lt(&self, a: &Expr, b: &Expr) -> Result<bool>;
    fn sd_le(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `_sqrtdenest0(expr)`.
    fn sqrtdenest0(&self, expr: &Expr) -> Result<Expr>;
    /// `_sqrtdenest_rec(expr)`; `None` is `SqrtdenestStopIteration`.
    fn sqrtdenest_rec(&self, expr: &Expr) -> Result<Option<Expr>>;
    /// `_sqrtdenest1(expr, denester)`.
    fn sqrtdenest1(&self, expr: &Expr, denester: bool) -> Result<Expr>;
    /// `_sqrt_symbolic_denest(a, b, r)`.
    fn sqrt_symbolic_denest(&self, a: &Expr, b: &Expr, r: &Expr) -> Result<Option<Expr>>;
    /// `_denester(nested, av0, h, max_depth_level)`.
    fn denester(
        &self,
        nested: &[Expr],
        av0: &mut Av0,
        h: i64,
        max_depth_level: i64,
    ) -> Result<Denested>;
    /// `_sqrt_ratcomb(cs, args)`.
    fn sqrt_ratcomb(&self, cs: Vec<Expr>, args: Vec<Expr>) -> Result<Expr>;
}

impl SqrtdenestContextInternal for crate::Context {
    fn sd_sqrt(&self, e: &Expr) -> Expr {
        self.pow_(e, &self.half())
    }
    fn sd_m2(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn sd_a2(&self, a: &Expr, b: &Expr) -> Expr {
        self.add_(vec![a.clone(), b.clone()])
    }
    fn sd_sq(&self, a: &Expr) -> Expr {
        self.pow_(a, &self.int(2))
    }
    fn mul_from_args(&self, mut args: Vec<Expr>) -> Expr {
        match args.len() {
            0 => self.one(),
            1 => args.pop().unwrap(),
            _ => self.raw_mul(args),
        }
    }
    fn sd_truth(&self, k: Compound, a: &Expr, b: &Expr) -> Result<bool> {
        let r = self.relational(k, a, b)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::Type(
                "cannot determine truth value of Relational".into(),
            )),
        }
    }
    fn sd_lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.sd_truth(Compound::StrictLessThan, a, b)
    }
    fn sd_le(&self, a: &Expr, b: &Expr) -> Result<bool> {
        self.sd_truth(Compound::LessThan, a, b)
    }
    fn sqrtdenest0(&self, expr: &Expr) -> Result<Expr> {
        if is_sqrt(expr) {
            let attempt = (|| {
                let (n, d) = self.as_numer_denom(expr);
                if d.is_one() {
                    let Node::Pow([nb, _]) = n.node() else {
                        return Err(Error::Unsupported(
                            "sqrtdenest: a numerator that is not a power".into(),
                        ));
                    };
                    let mut expr = expr.clone();
                    if let Node::Add(_) = nb.node() {
                        let mut args = sympy_args(nb);
                        args.sort_by_key(sort_key);
                        if args.len() > 2 && args.iter().all(|x| is_integer_number(&self.sd_sq(x)))
                        {
                            if let Some(r) = self.sqrtdenest_rec(&n)? {
                                return Ok(r);
                            }
                        }
                        let mut terms = vec![];
                        for x in &args {
                            terms.push(self.sqrtdenest0(x)?);
                        }
                        expr = self.sd_sqrt(&self.mexpand_(&self.add_(terms)));
                    }
                    return self.sqrtdenest1(&expr, true);
                }
                let n = self.sqrtdenest0(&n)?;
                let d = self.sqrtdenest0(&d)?;
                Ok(self.div_(&n, &d))
            })();
            // An uncertified ordering is not evidence for a principal root.
            // Keep correct denestings, and leave only the failing complex
            // nested root intact when the real-order algorithm cannot apply.
            if matches!(&attempt, Err(Error::Type(message)) if
                message.starts_with("Invalid comparison of non-real ")
                    || message == "cannot determine truth value of Relational")
            {
                let base = &expr.args()[0];
                let real = facts(base).extended_real();
                let might_be_nonreal = real == Some(false)
                    || (real.is_none()
                        && crate::traverse::has_where(base, |e| {
                            matches!(e.node(), Node::Special(Special::ImaginaryUnit))
                        }));
                if might_be_nonreal && crate::traverse::has_where(base, is_sqrt) {
                    return Ok(expr.clone());
                }
            }
            return attempt;
        }
        if let Node::Add(_) = expr.node() {
            let mut cs = vec![];
            let mut args = vec![];
            for arg in sympy_args(expr) {
                let (c, a) = self.as_coeff_mul(&arg);
                cs.push(c.expr(self));
                args.push(a);
            }
            // `sqrt_ratcomb` reads every term as `c*sqrt(base)`; a
            // reciprocal `base**(-1/2)` would be taken for `sqrt(base)`.
            if cs.iter().all(is_rational) && args.iter().all(is_positive_sqrt) {
                return self.sqrt_ratcomb(cs, args);
            }
        }
        if Self::is_expr_node(expr) {
            let args = sympy_args(expr);
            if !args.is_empty() {
                let mut new = vec![];
                for a in &args {
                    new.push(self.sqrtdenest0(a)?);
                }
                return self.rebuild(expr.node(), new);
            }
        }
        Ok(expr.clone())
    }
    fn sqrtdenest_rec(&self, expr: &Expr) -> Result<Option<Expr>> {
        let Node::Pow([base, _]) = expr.node() else {
            return self.poly_sqrtdenest(expr, 3).map(Some);
        };
        if self.sd_lt(base, &self.zero())? {
            let inner = self.sqrtdenest_rec(&self.sd_sqrt(&self.neg_(base)))?;
            return Ok(inner.map(|x| self.sd_m2(&self.imaginary_unit(), &x)));
        }
        let (g, a, b) = bela_core::ext::simplify_residual::split_surds(self, base)?;
        let mut a = self.sd_m2(&a, &self.sd_sqrt(&g));
        let mut b = b;
        if self.sd_lt(&a, &b)? {
            std::mem::swap(&mut a, &mut b);
        }
        let c2 = self.mexpand_(&self.sub_(&self.sd_sq(&a), &self.sd_sq(&b)));
        let c = if sympy_args(&c2).len() > 2 {
            let (g, a1, b1) = bela_core::ext::simplify_residual::split_surds(self, &c2)?;
            let mut a1 = self.sd_m2(&a1, &self.sd_sqrt(&g));
            let mut b1 = b1;
            if self.sd_lt(&a1, &b1)? {
                std::mem::swap(&mut a1, &mut b1);
            }
            let c2_1 = self.mexpand_(&self.sub_(&self.sd_sq(&a1), &self.sd_sq(&b1)));
            let Some(c_1) = self.sqrtdenest_rec(&self.sd_sqrt(&c2_1))? else {
                return Ok(None);
            };
            let Some(d_1) = self.sqrtdenest_rec(&self.sd_sqrt(&self.sd_a2(&a1, &c_1)))? else {
                return Ok(None);
            };
            let (num, den) = bela_core::ext::simplify_residual::rad_rationalize(self, &b1, &d_1)?;
            let s2 = self.sd_sqrt(&self.int(2));
            self.mexpand_(&self.sd_a2(
                &self.div_(&d_1, &s2),
                &self.div_(&num, &self.sd_m2(&den, &s2)),
            ))
        } else {
            self.sqrtdenest1(&self.sd_sqrt(&c2), true)?
        };
        if sqrt_depth(&c) > 1 {
            return Ok(None);
        }
        let ac = self.sd_a2(&a, &c);
        if sympy_args(&ac).len() >= sympy_args(expr).len()
            && self.count_ops(&ac) >= self.count_ops(base)
        {
            return Ok(None);
        }
        let d = self.poly_sqrtdenest(&self.sd_sqrt(&ac), 3)?;
        if sqrt_depth(&d) > 1 {
            return Ok(None);
        }
        let (num, den) = bela_core::ext::simplify_residual::rad_rationalize(self, &b, &d)?;
        let s2 = self.sd_sqrt(&self.int(2));
        let r = self.sd_a2(
            &self.div_(&d, &s2),
            &self.div_(&num, &self.sd_m2(&den, &s2)),
        );
        let r = bela_core::ext::simplify_residual::radsimp(self, &r, true, 4)?;
        Ok(Some(self.mexpand_(&r)))
    }
    fn sqrtdenest1(&self, expr: &Expr, denester: bool) -> Result<Expr> {
        if !is_sqrt(expr) {
            return Ok(expr.clone());
        }
        let a = expr.args()[0].clone();
        if is_atom(&a) {
            return Ok(expr.clone());
        }
        let val = self.poly_sqrt_match(&a)?;
        if val.is_empty() {
            return Ok(expr.clone());
        }
        let (a, b, r) = (val[0].clone(), val[1].clone(), val[2].clone());
        let d2 = self.mexpand_(&self.sub_(&self.sd_sq(&a), &self.sd_m2(&self.sd_sq(&b), &r)));
        if is_rational(&d2) {
            if facts(&d2).positive() == Some(true) {
                if let Some(z) = self.poly_sqrt_numeric_denest(&a, &b, &r, &d2) {
                    return Ok(z);
                }
            } else {
                let dr2 = self.mexpand_(&self.sd_m2(&self.neg_(&d2), &r));
                let dr = self.sd_sqrt(&dr2);
                if is_rational(&dr) {
                    let br = self.mexpand_(&self.sd_m2(&b, &r));
                    if let Some(z) = self.poly_sqrt_numeric_denest(&br, &a, &r, &dr2) {
                        let r4 = self.pow_(&r, &self.rat(Integer::from(1), Integer::from(4)));
                        return Ok(self.div_(&z, &r4));
                    }
                }
            }
        } else if let Some(z) = self.sqrt_symbolic_denest(&a, &b, &r)? {
            return Ok(z);
        }
        if !denester || !is_algebraic(expr) {
            return Ok(expr.clone());
        }
        if let Some(res) = self.poly_sqrt_biquadratic_denest(expr, &a, &b, &r, &d2)? {
            if truthy(&res) {
                return Ok(res);
            }
        }
        let mut av0: Av0 = [Some(a), Some(b), Some(r), Some(d2)];
        let e2 = bela_core::ext::simplify_residual::radsimp(self, &self.sd_sq(expr), true, 4)?;
        let (z, _) = self.denester(&[e2], &mut av0, 0, sqrt_depth(expr))?;
        if av0[1].is_none() {
            return Ok(expr.clone());
        }
        if let Some(z) = z {
            if sqrt_depth(&z) == sqrt_depth(expr) && self.count_ops(&z) > self.count_ops(expr) {
                return Ok(expr.clone());
            }
            return Ok(z);
        }
        Ok(expr.clone())
    }
    fn sqrt_symbolic_denest(&self, a: &Expr, b: &Expr, r: &Expr) -> Result<Option<Expr>> {
        let rval = self.poly_sqrt_match(r)?;
        if rval.is_empty() {
            return Ok(None);
        }
        let (ra, rb, rr) = (&rval[0], &rval[1], &rval[2]);
        if !truthy(rb) {
            return Ok(None);
        }
        let y = self.dummy(Some("y"), &[(Fact::Positive, true)], None)?;
        let rep = self.div_(&self.sub_(&self.sd_sq(&y), ra), rb);
        let sub = self.subs(a, &self.sd_sqrt(rr), &rep)?;
        let newa = match self.poly_new(&sub, std::slice::from_ref(&y), None) {
            Ok(p) => p,
            Err(Error::Polynomial(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        if self.poly_degree(&newa, 0) != Some(2) {
            return Ok(None);
        }
        let co = self.poly_all_coeffs(&newa)?;
        let (ca, cb, cc) = (&co[0], &co[1], &co[2]);
        let cb = self.sd_a2(cb, b);
        let four_ca_cc = self.sd_m2(&self.sd_m2(&self.int(4), ca), cc);
        let t = self.mexpand_(&self.sub_(&self.sd_sq(&cb), &four_ca_cc));
        if !self.equals_is_true(&t, &self.zero())? {
            return Ok(None);
        }
        let inner = self.sd_a2(
            &self.sd_sqrt(r),
            &self.div_(&cb, &self.sd_m2(&self.int(2), ca)),
        );
        let mut z = self.sd_sqrt(&self.sd_m2(ca, &self.sd_sq(&inner)));
        if crate::assume::is_number(&z) {
            let (c, p) = self.as_content_primitive(&z, true);
            z = self.mexpand_(&self.mul_from_args(vec![c, p]));
        }
        Ok(Some(z))
    }
    fn denester(
        &self,
        nested: &[Expr],
        av0: &mut Av0,
        h: i64,
        max_depth_level: i64,
    ) -> Result<Denested> {
        if h > max_depth_level {
            return Ok((None, None));
        }
        if av0[1].is_none() {
            return Ok((None, None));
        }
        let n = nested.len();
        let fallback = || (Some(self.sd_sqrt(&nested[n - 1])), Some(vec![0u8; n]));
        if av0[0].is_none() && nested.iter().all(|x| x.as_number().is_some()) {
            for f in subsets(n) {
                let picked: Vec<Expr> = (0..f.len())
                    .filter(|&i| f[i] == 1)
                    .map(|i| nested[i].clone())
                    .collect();
                let mut p = self.mexpand_(&self.mul_(picked));
                if f.iter().filter(|&&x| x == 1).count() > 1 && f[f.len() - 1] == 1 {
                    p = self.neg_(&p);
                }
                let sqp = self.sd_sqrt(&p);
                if is_rational(&sqp) {
                    return Ok((Some(sqp), Some(f)));
                }
            }
            return Ok(fallback());
        }
        let r_val: Expr;
        let values: Vec<Vec<Expr>>;
        let nested2: Vec<Expr>;
        if av0[0].is_some() {
            values = vec![vec![av0[0].clone().unwrap(), av0[1].clone().unwrap()]];
            r_val = av0[2].clone().unwrap();
            nested2 = vec![av0[3].clone().unwrap(), r_val.clone()];
            av0[0] = None;
        } else {
            let mut vals = vec![];
            for e in nested {
                let v = self.poly_sqrt_match(e)?;
                if !v.is_empty() {
                    vals.push(v);
                }
            }
            let mut rr: Option<Expr> = None;
            for v in &vals {
                if truthy(&v[2]) {
                    match &rr {
                        Some(r) => {
                            if *r != v[2] {
                                av0[1] = None;
                                return Ok((None, None));
                            }
                        }
                        None => rr = Some(v[2].clone()),
                    }
                }
            }
            let Some(r) = rr else {
                return Ok(fallback());
            };
            let mut n2: Vec<Expr> = vals
                .iter()
                .map(|v| {
                    self.sub_(
                        &self.mexpand_(&self.sd_sq(&v[0])),
                        &self.mexpand_(&self.sd_m2(&r, &self.sd_sq(&v[1]))),
                    )
                })
                .collect();
            n2.push(r.clone());
            values = vals;
            r_val = r;
            nested2 = n2;
        }
        let (d, f) = self.denester(&nested2, av0, h + 1, max_depth_level)?;
        let Some(f) = f.filter(|f| !f.is_empty()) else {
            return Ok((None, None));
        };
        let d = d.expect("a value with f");
        let fi = |i: usize| -> Result<u8> {
            f.get(i)
                .copied()
                .ok_or_else(|| Error::Unsupported("sqrtdenest: list index out of range".into()))
        };
        let mut any = false;
        for i in 0..n {
            any |= fi(i)? == 1;
        }
        if !any {
            let v = values.last().expect("values");
            let res = self.sd_sqrt(&self.sd_a2(&v[0], &self.mexpand_(&self.sd_m2(&v[1], &d))));
            return Ok((Some(res), Some(f)));
        }
        let mut picked = vec![];
        for (i, x) in nested.iter().enumerate() {
            if fi(i)? == 1 {
                picked.push(x.clone());
            }
        }
        let p = self.mul_(picked);
        let mut v = self.poly_sqrt_match(&p)?;
        if v.len() < 2 {
            return Err(Error::Unsupported(
                "sqrtdenest: list index out of range".into(),
            ));
        }
        if let Some(k) = f.iter().position(|&x| x == 1) {
            if k < n - 1 && fi(n - 1)? == 1 {
                v[0] = self.neg_(&v[0]);
                v[1] = self.neg_(&v[1]);
            }
        }
        let s2r = self.sd_sqrt(&self.int(2));
        if fi(n)? == 0 {
            let vad = self.mexpand_(&self.sd_a2(&v[0], &d));
            if self.sd_le(&vad, &self.zero())? {
                return Ok(fallback());
            }
            if !(sqrt_depth(&vad) <= sqrt_depth(&r_val) + 1
                || self.sd_sq(&vad).as_number().is_some())
            {
                av0[1] = None;
                return Ok((None, None));
            }
            let sqvad = self.sqrtdenest1(&self.sd_sqrt(&vad), false)?;
            if sqrt_depth(&sqvad) > sqrt_depth(&r_val) + 1 {
                av0[1] = None;
                return Ok((None, None));
            }
            let sqvad1 = bela_core::ext::simplify_residual::radsimp(
                self,
                &self.div_(&self.one(), &sqvad),
                true,
                4,
            )?;
            let t = self.sd_m2(&self.sd_m2(&v[1], &self.sd_sqrt(&r_val)), &sqvad1);
            let res = self.mexpand_(&self.sd_a2(&self.div_(&sqvad, &s2r), &self.div_(&t, &s2r)));
            return Ok((Some(res), Some(f)));
        }
        let s2 = self.sd_a2(&self.mexpand_(&self.sd_m2(&v[1], &r_val)), &d);
        if self.sd_le(&s2, &self.zero())? {
            return Ok(fallback());
        }
        let fr = self.pow_(
            &self.mexpand_(&r_val),
            &self.rat(Integer::from(1), Integer::from(4)),
        );
        let s = self.sd_sqrt(&s2);
        let res = self.mexpand_(&self.sd_a2(
            &self.div_(&s, &self.sd_m2(&s2r, &fr)),
            &self.div_(&self.sd_m2(&v[0], &fr), &self.sd_m2(&s2r, &s)),
        ));
        Ok((Some(res), Some(f)))
    }
    fn sqrt_ratcomb(&self, mut cs: Vec<Expr>, mut args: Vec<Expr>) -> Result<Expr> {
        loop {
            let mut found = None;
            'outer: for i in 0..args.len().saturating_sub(1) {
                for j in i + 1..args.len() {
                    let s1 = &args[i].args()[0];
                    let s2 = &args[j].args()[0];
                    let p = self.mexpand_(&self.sd_m2(s1, s2));
                    let sp = self.sd_sqrt(&p);
                    let s = self.poly_sqrtdenest(&sp, 3)?;
                    if s != sp {
                        found = Some((s, i, j));
                        break 'outer;
                    }
                }
            }
            let Some((s, i1, i2)) = found else {
                let terms = cs
                    .iter()
                    .zip(&args)
                    .map(|(c, a)| self.sd_m2(c, a))
                    .collect();
                return Ok(self.add_(terms));
            };
            let c2 = cs.remove(i2);
            args.remove(i2);
            let a1b = args[i1].args()[0].clone();
            let t = bela_core::ext::simplify_residual::radsimp(
                self,
                &self.div_(&self.sd_m2(&c2, &s), &a1b),
                true,
                4,
            )?;
            cs[i1] = self.sd_a2(&cs[i1], &t);
        }
    }
}

/// A power with exponent exactly `+1/2`.
fn is_positive_sqrt(e: &Expr) -> bool {
    let Node::Pow([_, x]) = e.node() else {
        return false;
    };
    matches!(
        x.as_number(),
        Some(Number::Rational(r)) if *r.numer() == Integer::from(1) && *r.denom() == Integer::from(2)
    )
}
