//! The operators of `sympy/simplify/hyperexpand.py`: polynomials in
//! `z*d/dz` that shift (`ShiftA`, `ShiftB`, `MeijerShiftA` ... `D`),
//! unshift (`UnShiftA`, `UnShiftB`, `MeijerUnShiftA` ... `D`) or cancel
//! (`ReduceOrder`, `meijer_plus`, `meijer_minus`) parameters, their
//! application (`apply_operators`, `make_derivative_operator`),
//! `reduce_order` and `reduce_order_meijer`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::display::to_str;
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::number::Number;

use super::{GFn, HyperFn, Mat, Op};
use crate::build::summation_support::unsupported;

/// `str(list)` of SymPy objects.
fn list_str(v: &[Expr]) -> String {
    let items: Vec<String> = v.iter().map(to_str).collect();
    format!("[{}]", items.join(", "))
}

/// The unshift operators of Meijer G-functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MeijerUnShift {
    /// Decrement an upper b index.
    A,
    /// Increment an upper a index.
    B,
    /// Decrement a lower b index.
    C,
    /// Increment a lower a index.
    D,
}

/// The shift operators of Meijer G-functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MeijerShift {
    /// Increment an upper b index.
    A,
    /// Decrement an upper a index.
    B,
    /// Increment a lower b index.
    C,
    /// Decrement a lower a index.
    D,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandOpsContext {
    /// `MultOperator(e)` (any operator from its polynomial `Poly(e, x)`).
    fn hx_op(&self, e: &Expr, x: &Expr) -> Result<Op>;
    /// `ShiftA(ai)`.
    fn hx_shift_a(&self, ai: &Expr, x: &Expr) -> Result<Op>;
    /// `ShiftB(bi)`.
    fn hx_shift_b(&self, bi: &Expr, x: &Expr) -> Result<Op>;
    /// `UnShiftA(ap, bq, i, z)`.
    fn hx_unshift_a(&self, ap: &[Expr], bq: &[Expr], i: usize, z: &Expr, x: &Expr) -> Result<Op>;
    /// `UnShiftB(ap, bq, i, z)`.
    fn hx_unshift_b(&self, ap: &[Expr], bq: &[Expr], i: usize, z: &Expr, x: &Expr) -> Result<Op>;
    /// `MeijerShiftA(bi)` ... `MeijerShiftD(bi)`.
    fn hx_meijer_shift(&self, kind: MeijerShift, bi: &Expr, x: &Expr) -> Result<Op>;
    /// `MeijerUnShiftA(an, ap, bm, bq, i, z)` ... `MeijerUnShiftD`.
    fn hx_meijer_unshift(
        &self,
        kind: MeijerUnShift,
        g: &GFn,
        i: usize,
        z: &Expr,
        x: &Expr,
    ) -> Result<Op>;
    /// `ReduceOrder(ai, bj)`, or `None`.
    fn hx_reduce_op(&self, ai: &Expr, bj: &Expr, x: &Expr) -> Result<Option<Op>>;
    /// `ReduceOrder.meijer_minus(b, a)`.
    fn hx_meijer_minus(&self, b: &Expr, a: &Expr, x: &Expr) -> Result<Option<Op>>;
    /// `ReduceOrder.meijer_plus(a, b)`.
    fn hx_meijer_plus(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<Option<Op>>;
    /// `make_simp(z)(expr)`.
    fn hx_simp(&self, e: &Expr, z: &Expr) -> Result<Expr>;
    /// `make_derivative_operator(M, z)(C)`: `z*C' + C*M`, simplified.
    fn hx_deriv(&self, c: &[Expr], m: &Mat, z: &Expr) -> Result<Vec<Expr>>;
    /// `reduce_order(func)`.
    fn hx_reduce_order(&self, func: &HyperFn, x: &Expr) -> Result<(HyperFn, Vec<Op>)>;
    /// `reduce_order_meijer(func)`.
    fn hx_reduce_order_meijer(&self, func: &GFn, x: &Expr) -> Result<(GFn, Vec<Op>)>;
}

impl HyperexpandOpsContext for crate::Context {
    fn hx_op(&self, e: &Expr, x: &Expr) -> Result<Op> {
        Ok(Op {
            coeffs: self.hx_coeffs(e, x)?,
            label: None,
            kind: "MultOperator",
        })
    }
    fn hx_shift_a(&self, ai: &Expr, x: &Expr) -> Result<Op> {
        if ai.is_zero() {
            return Err(Error::InvalidArgument(
                "Cannot increment zero upper index.".into(),
            ));
        }
        let mut op = self.hx_op(&self.add_(vec![self.div_(x, ai), self.one()]), x)?;
        let lead = op.coeffs.last().cloned().unwrap_or_else(|| self.one());
        op.kind = "ShiftA";
        op.label = Some(format!(
            "<Increment upper {}.>",
            to_str(&self.div_(&self.one(), &lead))
        ));
        Ok(op)
    }
    fn hx_shift_b(&self, bi: &Expr, x: &Expr) -> Result<Op> {
        if bi.is_one() {
            return Err(Error::InvalidArgument(
                "Cannot decrement unit lower index.".into(),
            ));
        }
        let d = self.sub_(bi, &self.one());
        let mut op = self.hx_op(&self.add_(vec![self.div_(x, &d), self.one()]), x)?;
        let lead = op.coeffs.last().cloned().unwrap_or_else(|| self.one());
        let v = self.add_(vec![self.div_(&self.one(), &lead), self.one()]);
        op.kind = "ShiftB";
        op.label = Some(format!("<Decrement lower {}.>", to_str(&v)));
        Ok(op)
    }
    fn hx_unshift_a(&self, ap: &[Expr], bq: &[Expr], i: usize, z: &Expr, x: &Expr) -> Result<Op> {
        let label = format!(
            "<Decrement upper index #{i} of {}, {}.>",
            list_str(ap),
            list_str(bq)
        );
        let one = self.one();
        let mut ap = ap.to_vec();
        let ai = self.sub_(&ap.remove(i), &one);
        if ai.is_zero() {
            return Err(Error::InvalidArgument(
                "Cannot decrement unit upper index.".into(),
            ));
        }
        let mut m = self.mul_(vec![z.clone(), ai.clone()]);
        for a in &ap {
            m = self.mul_(vec![m, self.add_(vec![x.clone(), a.clone()])]);
        }
        let big_a = self.dummy(Some("A"), &[], None)?;
        let d = self.sub_(&self.mul_(vec![ai.clone(), big_a.clone()]), &ai);
        let mut n = d.clone();
        for b in bq {
            n = self.mul_(vec![n, self.add_(vec![d.clone(), self.sub_(b, &one)])]);
        }
        let n = self.expand_(&n);
        let np = crate::ext::polys::polys().all_coeffs(self, &n, std::slice::from_ref(&big_a))?;
        let b0 = self.neg_(np.last().expect("constant coefficient"));
        if b0.is_zero() {
            return Err(Error::InvalidArgument(
                "Cannot decrement upper index: cancels with lower".into(),
            ));
        }
        let sub = self.add_(vec![self.div_(x, &ai), one.clone()]);
        self.hx_unshift_end(&m, &np, &big_a, &sub, &b0, true, x, "UnShiftA", label)
    }
    fn hx_unshift_b(&self, ap: &[Expr], bq: &[Expr], i: usize, z: &Expr, x: &Expr) -> Result<Op> {
        let label = format!(
            "<Increment lower index #{i} of {}, {}.>",
            list_str(ap),
            list_str(bq)
        );
        let one = self.one();
        let mut bq = bq.to_vec();
        let bi = self.add_(vec![bq.remove(i), one.clone()]);
        if bi.is_zero() {
            return Err(Error::InvalidArgument(
                "Cannot increment -1 lower index.".into(),
            ));
        }
        let bi1 = self.sub_(&bi, &one);
        let mut m = self.mul_(vec![x.clone(), bi1.clone()]);
        for b in &bq {
            m = self.mul_(vec![
                m,
                self.sub_(&self.add_(vec![x.clone(), b.clone()]), &one),
            ]);
        }
        let big_b = self.dummy(Some("B"), &[], None)?;
        let d = self.add_(vec![
            self.sub_(&self.mul_(vec![bi1.clone(), big_b.clone()]), &bi),
            one.clone(),
        ]);
        let mut n = z.clone();
        for a in ap {
            n = self.mul_(vec![n, self.add_(vec![d.clone(), a.clone()])]);
        }
        let n = self.expand_(&n);
        let np = crate::ext::polys::polys().all_coeffs(self, &n, std::slice::from_ref(&big_b))?;
        let b0 = np.last().expect("constant coefficient").clone();
        if b0.is_zero() {
            return Err(Error::InvalidArgument(
                "Cannot increment index: cancels with upper".into(),
            ));
        }
        let sub = self.add_(vec![self.div_(x, &bi1), one.clone()]);
        self.hx_unshift_end(&m, &np, &big_b, &sub, &b0, false, x, "UnShiftB", label)
    }
    fn hx_meijer_shift(&self, kind: MeijerShift, bi: &Expr, x: &Expr) -> Result<Op> {
        let one = self.one();
        let p = match kind {
            MeijerShift::A => self.sub_(bi, x),
            MeijerShift::B => self.add_(vec![self.sub_(&one, bi), x.clone()]),
            MeijerShift::C => self.sub_(x, bi),
            MeijerShift::D => self.sub_(&self.sub_(bi, &one), x),
        };
        let mut op = self.hx_op(&p, x)?;
        op.kind = match kind {
            MeijerShift::A => "MeijerShiftA",
            MeijerShift::B => "MeijerShiftB",
            MeijerShift::C => "MeijerShiftC",
            MeijerShift::D => "MeijerShiftD",
        };
        // all_coeffs()[1]: the constant term
        let c = op.coeffs.first().cloned().unwrap_or_else(|| self.zero());
        op.label = Some(match kind {
            MeijerShift::A => format!("<Increment upper b={}.>", to_str(&c)),
            MeijerShift::B => format!("<Decrement upper a={}.>", to_str(&self.sub_(&one, &c))),
            MeijerShift::C => format!("<Increment lower b={}.>", to_str(&self.neg_(&c))),
            MeijerShift::D => format!(
                "<Decrement lower a={}.>",
                to_str(&self.add_(vec![c.clone(), one.clone()]))
            ),
        });
        Ok(op)
    }
    fn hx_meijer_unshift(
        &self,
        kind: MeijerUnShift,
        g: &GFn,
        i: usize,
        z: &Expr,
        x: &Expr,
    ) -> Result<Op> {
        let what = match kind {
            MeijerUnShift::A => "Decrement upper b index",
            MeijerUnShift::B => "Increment upper a index",
            MeijerUnShift::C => "Decrement lower b index",
            MeijerUnShift::D => "Increment lower a index",
        };
        let label = format!(
            "<{what} #{i} of {}, {}, {}, {}.>",
            list_str(&g.an),
            list_str(&g.ap),
            list_str(&g.bm),
            list_str(&g.bq)
        );
        let one = self.one();
        let (mut an, mut ap, mut bm, mut bq) =
            (g.an.clone(), g.ap.clone(), g.bm.clone(), g.bq.clone());
        let var = self.dummy(
            Some(match kind {
                MeijerUnShift::A => "A",
                MeijerUnShift::C => "C",
                _ => "B",
            }),
            &[],
            None,
        )?;
        // m: the polynomial in x; n: the polynomial in var; sub: var in x
        let (m, n, sub, msg) = match kind {
            MeijerUnShift::A | MeijerUnShift::C => {
                let bi = if kind == MeijerUnShift::A {
                    self.sub_(&bm.remove(i), &one)
                } else {
                    self.sub_(&bq.remove(i), &one)
                };
                let mut m = vec![one.clone()];
                m.extend(bm.iter().map(|b| self.sub_(b, x)));
                m.extend(bq.iter().map(|b| self.sub_(x, b)));
                let d = if kind == MeijerUnShift::A {
                    self.sub_(&bi, &var)
                } else {
                    self.add_(vec![bi.clone(), var.clone()])
                };
                let mut n = vec![z.clone()];
                n.extend(
                    an.iter()
                        .map(|a| self.sub_(&self.add_(vec![d.clone(), one.clone()]), a)),
                );
                n.extend(ap.iter().map(|a| self.sub_(&self.sub_(a, &one), &d)));
                let sub = if kind == MeijerUnShift::A {
                    self.sub_(&bi, x)
                } else {
                    self.sub_(x, &bi)
                };
                let msg = if kind == MeijerUnShift::A {
                    "Cannot decrement upper b index (cancels)"
                } else {
                    "Cannot decrement lower b index (cancels)"
                };
                (self.mul_(m), self.mul_(n), sub, msg)
            }
            MeijerUnShift::B | MeijerUnShift::D => {
                let ai = if kind == MeijerUnShift::B {
                    self.add_(vec![an.remove(i), one.clone()])
                } else {
                    self.add_(vec![ap.remove(i), one.clone()])
                };
                let mut m = vec![z.clone()];
                m.extend(
                    an.iter()
                        .map(|a| self.add_(vec![self.sub_(&one, a), x.clone()])),
                );
                m.extend(ap.iter().map(|a| self.sub_(&self.sub_(a, &one), x)));
                let d = if kind == MeijerUnShift::B {
                    self.sub_(&self.add_(vec![var.clone(), ai.clone()]), &one)
                } else {
                    self.sub_(&self.sub_(&ai, &one), &var)
                };
                let mut n = vec![one.clone()];
                n.extend(bm.iter().map(|b| self.sub_(b, &d)));
                n.extend(bq.iter().map(|b| self.sub_(&d, b)));
                let sub = if kind == MeijerUnShift::B {
                    self.add_(vec![self.sub_(&one, &ai), x.clone()])
                } else {
                    self.sub_(&self.sub_(&ai, &one), x)
                };
                let msg = if kind == MeijerUnShift::B {
                    "Cannot increment upper a index (cancels)"
                } else {
                    "Cannot increment lower a index (cancels)"
                };
                (self.mul_(m), self.mul_(n), sub, msg)
            }
        };
        let n = self.expand_(&n);
        let np = crate::ext::polys::polys().all_coeffs(self, &n, std::slice::from_ref(&var))?;
        let b0 = np.last().expect("constant coefficient").clone();
        if b0.is_zero() {
            return Err(Error::InvalidArgument(msg.into()));
        }
        let name = match kind {
            MeijerUnShift::A => "MeijerUnShiftA",
            MeijerUnShift::B => "MeijerUnShiftB",
            MeijerUnShift::C => "MeijerUnShiftC",
            MeijerUnShift::D => "MeijerUnShiftD",
        };
        self.hx_unshift_end(&m, &np, &var, &sub, &b0, false, x, name, label)
    }
    fn hx_reduce_op(&self, ai: &Expr, bj: &Expr, x: &Expr) -> Result<Option<Op>> {
        let n = self.sub_(ai, bj);
        let Some(Number::Integer(nv)) = n.as_number() else {
            return Ok(None);
        };
        if nv.is_negative() {
            return Ok(None);
        }
        if facts(bj).integer() == Some(true) && facts(bj).nonpositive() == Some(true) {
            return Ok(None);
        }
        let nn = nv
            .to_i64()
            .ok_or_else(|| unsupported("a huge order reduction"))?;
        let mut p = self.one();
        for k in 0..nn {
            let bk = self.add_(vec![bj.clone(), self.int(k)]);
            let t = self.div_(&self.add_(vec![x.clone(), bk.clone()]), &bk);
            p = self.mul_(vec![p, t]);
        }
        let label = format!(
            "<Reduce order by cancelling upper {} with lower {}.>",
            to_str(ai),
            to_str(bj)
        );
        Ok(Some(self.hx_op_labeled(&p, x, "ReduceOrder", label)?))
    }
    fn hx_meijer_minus(&self, b: &Expr, a: &Expr, x: &Expr) -> Result<Option<Op>> {
        self.hx_reduce_meijer(b, a, -1, x)
    }
    fn hx_meijer_plus(&self, a: &Expr, b: &Expr, x: &Expr) -> Result<Option<Op>> {
        let one = self.one();
        self.hx_reduce_meijer(&self.sub_(&one, a), &self.sub_(&one, b), 1, x)
    }
    fn hx_simp(&self, e: &Expr, z: &Expr) -> Result<Expr> {
        let (numer, denom) = self.as_numer_denom(e);
        let numer = self.expand_(&numer);
        let zs = std::slice::from_ref(z);
        let (c, n, d) = crate::ext::polys::polys().polynomial_cancel(self, &numer, &denom, zs)?;
        let r = self.mul_(vec![c, n]);
        Ok(self.div_(&r, &d))
    }
    fn hx_deriv(&self, c: &[Expr], m: &Mat, z: &Expr) -> Result<Vec<Expr>> {
        let n = c.len();
        let mut out = Vec::with_capacity(n);
        for j in 0..n {
            let dz = self.mul_(vec![z.clone(), self.diff1(&c[j], z)?]);
            let mut terms = Vec::with_capacity(n);
            for i in 0..n {
                terms.push(self.mul_(vec![c[i].clone(), m[i][j].clone()]));
            }
            let cm = self.add_(terms);
            out.push(self.hx_simp(&self.add_(vec![dz, cm]), z)?);
        }
        Ok(out)
    }
    fn hx_reduce_order(&self, func: &HyperFn, x: &Expr) -> Result<(HyperFn, Vec<Op>)> {
        let (nap, nbq, ops) = self.hx_reduce_generic(&func.ap, &func.bq, false, &|a, b| {
            self.hx_reduce_op(a, b, x)
        })?;
        Ok((self.hx_fn(nap, nbq), ops))
    }
    fn hx_reduce_order_meijer(&self, func: &GFn, x: &Expr) -> Result<(GFn, Vec<Op>)> {
        let (nan, nbq, mut ops) = self.hx_reduce_generic(&func.an, &func.bq, true, &|a, b| {
            self.hx_meijer_plus(a, b, x)
        })?;
        let (nbm, nap, ops2) = self.hx_reduce_generic(&func.bm, &func.ap, false, &|b, a| {
            self.hx_meijer_minus(b, a, x)
        })?;
        ops.extend(ops2);
        Ok((self.hx_gfn(nan, nap, nbm, nbq), ops))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandOpsContextInternal {
    /// The coefficients (constant term first) of a polynomial in `x`.
    fn hx_coeffs(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    fn hx_op_labeled(&self, e: &Expr, x: &Expr, kind: &'static str, label: String) -> Result<Op>;
    /// The end of an unshift operator: `n` (a polynomial in `var`) without
    /// its constant term and divided by `var`, at `var = sub`; then
    /// `Poly((m - n)/b0, x)` (`n - m` when `swap`).
    fn hx_unshift_end(
        &self,
        m: &Expr,
        np: &[Expr],
        var: &Expr,
        sub: &Expr,
        b0: &Expr,
        swap: bool,
        x: &Expr,
        kind: &'static str,
        label: String,
    ) -> Result<Op>;
    /// `Poly(coeffs, x).as_expr()` (highest degree first).
    fn hx_poly_from_coeffs(&self, cs: &[Expr], x: &Expr) -> Expr;
    /// `ReduceOrder._meijer(b, a, sign)`: cancel `b + sign*s` and
    /// `a + sign*s`, or `None`.
    fn hx_reduce_meijer(&self, b: &Expr, a: &Expr, sign: i64, x: &Expr) -> Result<Option<Op>>;
    /// `Operator.apply(obj, op)` for a row of expressions.
    fn hx_apply(
        &self,
        o: &Op,
        obj: &[Expr],
        op: &dyn Fn(&[Expr]) -> Result<Vec<Expr>>,
    ) -> Result<Vec<Expr>>;
    /// `apply_operators(obj, ops, op)`.
    fn hx_apply_all(
        &self,
        obj: &[Expr],
        ops: &[Op],
        op: &dyn Fn(&[Expr]) -> Result<Vec<Expr>>,
    ) -> Result<Vec<Expr>>;
    /// `_reduce_order(ap, bq, gen, key)`: the parameters left and the
    /// operators.
    fn hx_reduce_generic(
        &self,
        ap: &[Expr],
        bq: &[Expr],
        neg_key: bool,
        make: &dyn Fn(&Expr, &Expr) -> Result<Option<Op>>,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Vec<Op>)>;
}

impl HyperexpandOpsContextInternal for crate::Context {
    fn hx_coeffs(&self, e: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let mut cs = crate::ext::polys::polys().all_coeffs(self, e, std::slice::from_ref(x))?;
        cs.reverse();
        Ok(cs)
    }
    fn hx_op_labeled(&self, e: &Expr, x: &Expr, kind: &'static str, label: String) -> Result<Op> {
        let mut op = self.hx_op(e, x)?;
        op.label = Some(label);
        op.kind = kind;
        Ok(op)
    }
    fn hx_unshift_end(
        &self,
        m: &Expr,
        np: &[Expr],
        var: &Expr,
        sub: &Expr,
        b0: &Expr,
        swap: bool,
        x: &Expr,
        kind: &'static str,
        label: String,
    ) -> Result<Op> {
        let mut cs = np.to_vec();
        cs.pop();
        let shifted = self.hx_poly_from_coeffs(&cs, var);
        let n2 = self.subs_(&shifted, var, sub)?;
        let n2 = crate::ext::polys::polys().polynomial_expr(self, &n2, std::slice::from_ref(x))?;
        let m = crate::ext::polys::polys().polynomial_expr(self, m, std::slice::from_ref(x))?;
        let d = if swap {
            self.sub_(&n2, &m)
        } else {
            self.sub_(&m, &n2)
        };
        self.hx_op_labeled(&self.div_(&d, b0), x, kind, label)
    }
    fn hx_poly_from_coeffs(&self, cs: &[Expr], x: &Expr) -> Expr {
        let n = cs.len();
        let terms = cs
            .iter()
            .enumerate()
            .map(|(k, c)| self.mul_(vec![c.clone(), self.pow_(x, &self.int((n - 1 - k) as i64))]))
            .collect();
        self.add_(terms)
    }
    fn hx_reduce_meijer(&self, b: &Expr, a: &Expr, sign: i64, x: &Expr) -> Result<Option<Op>> {
        let n = self.sub_(b, a);
        if facts(&n).negative() == Some(true) {
            return Ok(None);
        }
        let Some(Number::Integer(nv)) = n.as_number() else {
            return Ok(None);
        };
        let nn = nv
            .to_i64()
            .ok_or_else(|| unsupported("a huge order reduction"))?;
        let sx = self.mul_(vec![self.int(sign), x.clone()]);
        let mut p = self.one();
        for k in 0..nn {
            p = self.mul_(vec![p, self.add_(vec![sx.clone(), a.clone(), self.int(k)])]);
        }
        let (ua, ub) = if sign == -1 {
            (to_str(b), to_str(a))
        } else {
            // Add(1, b - 1, evaluate=False), Add(1, a - 1, evaluate=False)
            let one = self.one();
            (
                format!("1 + {}", to_str(&self.sub_(b, &one))),
                format!("1 + {}", to_str(&self.sub_(a, &one))),
            )
        };
        let label = format!("<Reduce order by cancelling upper {ua} with lower {ub}.>");
        Ok(Some(self.hx_op_labeled(&p, x, "ReduceOrder", label)?))
    }
    fn hx_apply(
        &self,
        o: &Op,
        obj: &[Expr],
        op: &dyn Fn(&[Expr]) -> Result<Vec<Expr>>,
    ) -> Result<Vec<Expr>> {
        let mut diffs = vec![obj.to_vec()];
        for _ in 1..o.coeffs.len() {
            let next = op(diffs.last().expect("nonempty"))?;
            diffs.push(next);
        }
        let mut r: Vec<Expr> = diffs[0]
            .iter()
            .map(|d| self.mul_(vec![o.coeffs[0].clone(), d.clone()]))
            .collect();
        for (c, d) in o.coeffs[1..].iter().zip(&diffs[1..]) {
            for (rj, dj) in r.iter_mut().zip(d) {
                *rj = self.add_(vec![rj.clone(), self.mul_(vec![c.clone(), dj.clone()])]);
            }
        }
        Ok(r)
    }
    fn hx_apply_all(
        &self,
        obj: &[Expr],
        ops: &[Op],
        op: &dyn Fn(&[Expr]) -> Result<Vec<Expr>>,
    ) -> Result<Vec<Expr>> {
        let mut res = obj.to_vec();
        for o in ops.iter().rev() {
            res = self.hx_apply(o, &res, op)?;
        }
        Ok(res)
    }
    fn hx_reduce_generic(
        &self,
        ap: &[Expr],
        bq: &[Expr],
        neg_key: bool,
        make: &dyn Fn(&Expr, &Expr) -> Result<Option<Op>>,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Vec<Op>)> {
        let mut ap = ap.to_vec();
        let mut bq = bq.to_vec();
        if neg_key {
            // key=lambda x: default_sort_key(-x)
            let mut keys = crate::order::SortKeys;
            ap.sort_by_cached_key(|x| keys.key(&self.neg_(x)));
            bq.sort_by_cached_key(|x| keys.key(&self.neg_(x)));
        } else {
            Self::hx_sort_default(&mut ap);
            Self::hx_sort_default(&mut bq);
        }
        let mut nap = Vec::new();
        let mut ops = Vec::new();
        for a in ap {
            let mut found = None;
            for i in 0..bq.len() {
                if let Some(op) = make(&a, &bq[i])? {
                    found = Some((i, op));
                    break;
                }
            }
            match found {
                Some((i, op)) => {
                    bq.remove(i);
                    ops.push(op);
                }
                None => nap.push(a),
            }
        }
        Ok((nap, bq, ops))
    }
}
