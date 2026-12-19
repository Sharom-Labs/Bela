//! `nc_simplify`: simplify noncommutative products by collecting repeated
//! subterms into powers (`A*B*A*B -> (A*B)**2`).
//!
//! Ported from SymPy 1.14 (`sympy/simplify/simplify.py`), for expressions
//! and matrix expressions (`MatAdd`, `MatMul`, `MatPow` in place of `Add`,
//! `Mul`, `Pow`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask, commutes};
use crate::error::Result;
use crate::expr::{Context, Expr, Node};
use crate::number::Number;
use crate::order::sympy_args;
use bela_matrices::MatClass;
use bela_matrices::expressions::ops::Op;
use bela_matrices::expressions::{self as mx};

/// The classes `nc_simplify` works with: `Add`, `Mul`, `Pow`, `Symbol`, or
/// for a matrix expression `MatAdd`, `MatMul`, `MatPow`, `MatrixSymbol`.
#[derive(Clone, Copy)]
struct Classes {
    matrix: bool,
}

impl Classes {
    /// `isinstance(e, _Pow)`: its base and exponent.
    fn pow(self, e: &Expr) -> Option<(&Expr, &Expr)> {
        if self.matrix {
            // `Inverse` is a `MatPow` subclass.
            return matches!(mx::class(e), Some(MatClass::MatPow | MatClass::Inverse))
                .then(|| (&e.args()[0], &e.args()[1]));
        }
        pow_parts(e)
    }

    fn is_add(self, e: &Expr) -> bool {
        if self.matrix {
            mx::is(e, MatClass::MatAdd)
        } else {
            matches!(e.node(), Node::Add(_))
        }
    }

    fn is_mul(self, e: &Expr) -> bool {
        if self.matrix {
            mx::is(e, MatClass::MatMul)
        } else {
            matches!(e.node(), Node::Mul(_))
        }
    }

    fn is_symbol(self, e: &Expr) -> bool {
        if self.matrix {
            mx::is(e, MatClass::MatrixSymbol)
        } else {
            matches!(e.node(), Node::Symbol(_))
        }
    }

    /// `e.args`.
    fn args(self, e: &Expr) -> Vec<Expr> {
        if self.matrix {
            e.args().to_vec()
        } else {
            sympy_args(e)
        }
    }

    /// `_Pow(b, x)`.
    fn new_pow(self, c: &Context, b: &Expr, x: &Expr) -> Result<Expr> {
        if self.matrix {
            mx::matpow::new(c, b, x)
        } else {
            Ok(c.pow_(b, x))
        }
    }

    /// `_Mul(*args)`.
    fn new_mul(self, c: &Context, args: Vec<Expr>) -> Result<Expr> {
        if self.matrix {
            mx::matmul::new(c, args, true)
        } else {
            Ok(c.mul_(args))
        }
    }

    /// `b**x`.
    fn pow_op(self, c: &Context, b: &Expr, x: &Expr) -> Result<Expr> {
        if self.matrix && mx::is_matrix(b) {
            return Ok(mx::ops::binary(Op::Pow, b, x)?.unwrap_or_else(|| c.pow_(b, x)));
        }
        Ok(c.pow_(b, x))
    }

    /// `a*b`.
    fn mul_op(self, c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        if self.matrix {
            mx::ops::mul(a, b)
        } else {
            Ok(c.mul_(vec![a.clone(), b.clone()]))
        }
    }
}

/// Python's `seq[start:end]`, with negative indices counted from the end.
fn py_slice(seq: &[Expr], start: isize, end: isize) -> &[Expr] {
    let n = seq.len() as isize;
    let norm = |i: isize| -> usize {
        let i = if i < 0 { i + n } else { i };
        i.clamp(0, n) as usize
    };
    let (s, e) = (norm(start), norm(end));
    if s >= e { &[] } else { &seq[s..e] }
}

/// `_overlaps(args)`: `m[i][j]` lists the lengths `v` with
/// `args[j+1..j+1+v]` repeating the subterm ending at `args[i]`.
fn overlaps(args: &[Expr]) -> Vec<Vec<Vec<usize>>> {
    let n = args.len();
    let mut m: Vec<Vec<Vec<usize>>> = vec![
        args[1..]
            .iter()
            .map(|a| if *a == args[0] { vec![1, 0] } else { vec![0] })
            .collect(),
    ];
    for i in 1..n {
        let mut ov = vec![];
        for j in 0..n.saturating_sub(i + 1) {
            let mut overlap = vec![];
            for &v in &m[i - 1][j + 1] {
                if j + i + 1 + v < n && args[i] == args[j + i + 1 + v] {
                    overlap.push(v + 1);
                }
            }
            overlap.push(0);
            ov.push(overlap);
        }
        m.push(ov);
    }
    m
}

/// `get_score(s)`.
fn score(s: &Expr) -> usize {
    match s.node() {
        Node::Pow([b, _]) => score(b),
        Node::Add(_) | Node::Mul(_) => s.args().iter().map(score).sum(),
        _ => 1,
    }
}

fn pow_parts(e: &Expr) -> Option<(&Expr, &Expr)> {
    match e.node() {
        Node::Pow([b, x]) => Some((b, x)),
        _ => None,
    }
}

/// Python truthiness of a SymPy expression: false only for zero.
fn truthy(e: &Expr) -> bool {
    !e.is_zero()
}

/// `exp % 2 == 0`.
fn even(e: &Expr) -> bool {
    match e.as_number() {
        Some(Number::Integer(i)) => i.is_even(),
        // exactly an even integer (a normalized mantissa is odd)
        Some(Number::Float(f)) => num_traits::Zero::is_zero(&f.mpf().man) || f.mpf().exp >= 1,
        _ => false,
    }
}

/// `equal_valued(x, 1)`.
fn equal_one(e: &Expr) -> bool {
    match e.as_number() {
        Some(n @ Number::Float(_)) => n.cmp_value(&Number::one()) == std::cmp::Ordering::Equal,
        _ => e.is_one(),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NcSimplifyContext {
    /// `nc_simplify(expr, deep)`.
    fn nc_simplify_pub(&self, expr: &Expr, deep: bool) -> Result<Expr>;
}

impl NcSimplifyContext for crate::Context {
    fn nc_simplify_pub(&self, expr: &Expr, deep: bool) -> Result<Expr> {
        if !self.owns(expr) {
            return Err(crate::error::Error::ContextMismatch);
        }
        self.nc_simplify(expr, deep)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NcSimplifyContextInternal {
    /// `nc_simplify(expr, deep)`.
    fn nc_simplify(&self, expr: &Expr, deep: bool) -> Result<Expr>;
    fn nc_simplify_guarded(&self, expr: &Expr, deep: bool) -> Result<Expr>;
}

impl NcSimplifyContextInternal for crate::Context {
    fn nc_simplify(&self, expr: &Expr, deep: bool) -> Result<Expr> {
        crate::recursion::nested(|| self.nc_simplify_guarded(expr, deep))?
    }
    fn nc_simplify_guarded(&self, expr: &Expr, deep: bool) -> Result<Expr> {
        let k = Classes {
            matrix: mx::is_matrix(expr),
        };
        let done;
        let expr = if k.matrix {
            done = mx::doit::with_inv_expand(false, || mx::doit::doit(expr, true))?;
            &done
        } else {
            expr
        };
        let is_pow = k.pow(expr).is_some();
        if !(k.is_add(expr) || k.is_mul(expr) || is_pow) || commutes(expr) {
            return Ok(expr.clone());
        }
        let mut args: Vec<Expr> = if let Some((b, x)) = k.pow(expr) {
            return if deep {
                let p = k.new_pow(self, &self.nc_simplify(b, true)?, x)?;
                self.doit(&p)
            } else {
                Ok(expr.clone())
            };
        } else if k.is_add(expr) {
            let new = k
                .args(expr)
                .iter()
                .map(|a| self.nc_simplify(a, deep))
                .collect::<Result<Vec<_>>>()?;
            let sum = if k.matrix {
                mx::matadd::new(self, new, true)?
            } else {
                self.add_(new)
            };
            return self.doit(&sum);
        } else {
            let (c_args, nc) = if k.matrix {
                expr.args().iter().cloned().partition(commutes)
            } else {
                self.args_cnc_split(expr)
            };
            let com_coeff = self.mul_(c_args);
            if !equal_one(&com_coeff) {
                // SymPy can recurse here without end (when dividing
                // out the coefficient doesn't remove it); it then
                // raises RecursionError.
                if k.matrix {
                    let q = mx::ops::binary(Op::Div, expr, &com_coeff)?
                        .unwrap_or_else(|| self.div_(expr, &com_coeff));
                    let rest = self.nc_simplify(&q, deep)?;
                    return mx::ops::mul(&com_coeff, &rest);
                }
                let rest = self.nc_simplify(&self.div_(expr, &com_coeff), deep);
                return Ok(self.mul_(vec![com_coeff, rest?]));
            }
            nc
        };
        // _reduce_inverses
        let mut inv_tot: i64 = 0;
        {
            let mut inverses: Vec<Expr> = vec![];
            let mut out = vec![];
            let m1 = self.int(-1);
            for arg in args {
                let neg = k
                    .pow(&arg)
                    .is_some_and(|(_, x)| ask(x, Fact::ExtendedNegative) == Some(true));
                if neg {
                    inverses.insert(0, k.pow_op(self, &arg, &m1)?);
                    inv_tot += 1;
                } else {
                    if inverses.len() == 1 {
                        out.push(k.pow_op(self, &inverses[0], &m1)?);
                    } else if inverses.len() > 1 {
                        out.push(k.new_pow(self, &k.new_mul(self, inverses.clone())?, &m1)?);
                        inv_tot -= inverses.len() as i64 - 1;
                    }
                    inverses.clear();
                    out.push(arg);
                }
            }
            if !inverses.is_empty() {
                out.push(k.new_pow(self, &k.new_mul(self, inverses.clone())?, &m1)?);
                inv_tot -= inverses.len() as i64 - 1;
            }
            args = out;
        }
        let mut invert = false;
        if inv_tot as f64 > args.len() as f64 / 2.0 {
            invert = true;
            let m1 = self.int(-1);
            args = args
                .iter()
                .rev()
                .map(|a| k.pow_op(self, a, &m1))
                .collect::<Result<_>>()?;
        }
        if deep {
            args = args
                .iter()
                .map(|a| self.nc_simplify(a, true))
                .collect::<Result<Vec<_>>>()?;
        }
        let n = args.len();
        let ni = n as isize;
        let m = overlaps(&args);
        let mut simps: Vec<(Vec<Expr>, isize)> = vec![];
        let one = self.one();
        let zero = self.zero();
        let mut post = one.clone();
        let mut pre = one.clone();
        let mut max_simp_coeff: isize = 0;
        let mut simp: Option<(isize, Expr, Expr, isize)> = None;
        let mut rep: Vec<usize> = vec![];
        let mut exp: Option<Expr> = None;
        for i in 1..n {
            let mut simp_coeff: isize = 0;
            let mut l: isize = 0;
            let mut p;
            if i < n - 1 {
                rep = m[i][0].clone();
            }
            let mut start = i as isize;
            let mut end = i as isize + 1;
            let mut subterm: Vec<Expr>;
            if i == n - 1 || rep == [0] {
                let mut count = 0i64;
                subterm = vec![];
                if let Some((b, _)) = k.pow(&args[i]) {
                    if !k.is_symbol(b) {
                        subterm = k.args(b);
                        l = subterm.len() as isize;
                        let ii = i as isize;
                        // Matching arguments alone would erase function heads:
                        // adjoint(a).args == [a], but adjoint(a) != Mul(a).
                        if py_slice(&args, ii - l, ii) == subterm.as_slice()
                            && *b == k.new_mul(self, subterm.clone())?
                        {
                            count += 1;
                            start -= l;
                        }
                        if py_slice(&args, ii + 1, ii + 1 + l) == subterm.as_slice()
                            && *b == k.new_mul(self, subterm.clone())?
                        {
                            count += 1;
                            end += l;
                        }
                    }
                }
                if count == 0 {
                    continue;
                }
                let x = k.pow(&args[i]).unwrap().1.clone();
                p = self.add_(vec![self.int(count), x]);
            } else {
                l = rep[0] as isize;
                start -= l - 1;
                subterm = py_slice(&args, start, end).to_vec();
                p = self.int(2);
                end += l;
            }
            if simps.iter().any(|(k, v)| *k == subterm && *v >= start) {
                continue;
            }
            while end < ni {
                let e1 = (end - 1) as usize;
                if l >= 0 && m[e1][0].contains(&(l as usize)) {
                    p = self.add_(vec![p, one.clone()]);
                    end += l;
                } else if let Some((b, x)) = k.pow(&args[end as usize]) {
                    if k.args(b) == subterm {
                        p = self.add_(vec![p, x.clone()]);
                        end += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            let mut pre_exp = zero.clone();
            let mut pre_arg = one.clone();
            if start - l >= 0
                && py_slice(&args, start - l + 1, start) == &subterm[1.min(subterm.len())..]
            {
                let (pa, ex) = match k.pow(&subterm[0]) {
                    Some((b, x)) => (b.clone(), x.clone()),
                    None => (subterm[0].clone(), one.clone()),
                };
                pre_arg = pa;
                exp = Some(ex.clone());
                let at = &args[(start - l) as usize];
                if let Some((_, x)) = k.pow(at).filter(|(b, _)| **b == pre_arg) {
                    pre_exp = self.sub_(x, &ex);
                    start -= l;
                    p = self.add_(vec![p, one.clone()]);
                } else if *at == pre_arg {
                    pre_exp = self.sub_(&one, &ex);
                    start -= l;
                    p = self.add_(vec![p, one.clone()]);
                }
            }
            let mut post_exp = zero.clone();
            let mut post_arg = one.clone();
            if end + l - 1 < ni
                && !subterm.is_empty()
                && py_slice(&args, end, end + l - 1) == &subterm[..subterm.len() - 1]
            {
                let last = &subterm[subterm.len() - 1];
                let (pa, ex) = match k.pow(last) {
                    Some((b, x)) => (b.clone(), x.clone()),
                    None => (last.clone(), one.clone()),
                };
                post_arg = pa;
                exp = Some(ex.clone());
                let at = &args[(end + l - 1) as usize];
                if let Some((_, x)) = k.pow(at).filter(|(b, _)| **b == post_arg) {
                    post_exp = self.sub_(x, &ex);
                    end += l;
                    p = self.add_(vec![p, one.clone()]);
                } else if *at == post_arg {
                    post_exp = self.sub_(&one, &ex);
                    end += l;
                    p = self.add_(vec![p, one.clone()]);
                }
            }
            if truthy(&post_exp) && exp.as_ref().is_some_and(even) && start > 0 {
                let ex = self.div_(exp.as_ref().unwrap(), &self.int(2));
                exp = Some(ex.clone());
                let mut pre_e = one.clone();
                let mut post_e = one.clone();
                let at = &args[(start - 1) as usize];
                if let Some((_, x)) = k.pow(at).filter(|(b, _)| **b == post_arg) {
                    post_e = self.add_(vec![post_exp.clone(), ex.clone()]);
                    pre_e = self.sub_(x, &ex);
                } else if *at == post_arg {
                    post_e = self.add_(vec![post_exp.clone(), ex.clone()]);
                    pre_e = self.sub_(&one, &ex);
                }
                if pre_e.is_zero() || post_e.is_zero() {
                    if !truthy(&pre_exp) {
                        start -= 1;
                    }
                    post_exp = post_e;
                    pre_exp = pre_e;
                    pre_arg = post_arg.clone();
                    let pe = k.pow_op(self, &post_arg, &ex)?;
                    let mut s = vec![pe.clone()];
                    s.extend_from_slice(&subterm[..subterm.len() - 1]);
                    s.push(pe);
                    subterm = s;
                }
            }
            simp_coeff += end - start;
            if truthy(&post_exp) {
                simp_coeff -= 1;
            }
            if truthy(&pre_exp) {
                simp_coeff -= 1;
            }
            match simps.iter_mut().find(|(k, _)| *k == subterm) {
                Some(slot) => slot.1 = end,
                None => simps.push((subterm.clone(), end)),
            }
            if simp_coeff > max_simp_coeff {
                max_simp_coeff = simp_coeff;
                simp = Some((start, k.new_mul(self, subterm.clone())?, p, end));
                pre = k.pow_op(self, &pre_arg, &pre_exp)?;
                post = k.pow_op(self, &post_arg, &post_exp)?;
            }
        }
        let mut result = match simp {
            Some((s0, sub, p, s3)) => {
                let subterm = k.new_pow(self, &self.nc_simplify(&sub, deep)?, &p)?;
                let head = k.new_mul(self, py_slice(&args, 0, s0).to_vec())?;
                let pre2 = self.nc_simplify(&k.mul_op(self, &head, &pre)?, deep)?;
                let tail = k.new_mul(self, py_slice(&args, s3, ni).to_vec())?;
                let post2 = k.mul_op(self, &post, &self.nc_simplify(&tail, deep)?)?;
                let mut r = k.mul_op(self, &k.mul_op(self, &pre2, &subterm)?, &post2)?;
                if !pre2.is_one() || !post2.is_one() {
                    r = self.nc_simplify(&r, false)?;
                }
                r
            }
            None => k.new_mul(self, args)?,
        };
        if invert {
            result = k.new_pow(self, &result, &self.int(-1))?;
        }
        if k.matrix {
            return mx::doit::with_inv_expand(false, || mx::doit::doit(&result, true));
        }
        let f_expr = self.factor_nc(expr)?;
        if f_expr != *expr {
            let alt = self.nc_simplify(&f_expr, deep)?;
            if result != alt && score(&alt) < score(&result) {
                result = alt;
            }
        }
        Ok(result)
    }
}
