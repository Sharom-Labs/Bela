//! `_mask_nc` and `factor_nc`: factoring sums with noncommutative terms.
//!
//! Ported from SymPy 1.14 (`sympy/core/exprtools.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask, commutes};
use crate::build::expand::Hints;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::order::{sort_key, sympy_args};
use crate::powsimp::Combine;

/// The result of `_mask_nc`: the masked expression, the replacements
/// (dummy -> original) and the noncommutative symbols of the result.
pub struct MaskNc {
    pub expr: Expr,
    pub reps: Vec<(Expr, Expr)>,
    pub nc_syms: Vec<Expr>,
}

/// `common_prefix` (or `common_suffix` with `right`) of two sequences.
fn common_affix(a: &[Expr], b: &[Expr], right: bool) -> Vec<Expr> {
    let m = a.len().min(b.len());
    let mut k = 0;
    while k < m {
        let (x, y) = if right {
            (&a[a.len() - 1 - k], &b[b.len() - 1 - k])
        } else {
            (&a[k], &b[k])
        };
        if x != y {
            break;
        }
        k += 1;
    }
    if right {
        a[a.len() - k..].to_vec()
    } else {
        a[..k].to_vec()
    }
}

/// The permutations of `0..n` in `itertools.permutations` order, until
/// `f` returns true.
fn permutations(n: usize, f: &mut dyn FnMut(&[usize]) -> bool) {
    fn rec(
        cur: &mut Vec<usize>,
        used: &mut Vec<bool>,
        n: usize,
        f: &mut dyn FnMut(&[usize]) -> bool,
    ) -> bool {
        if cur.len() == n {
            return f(cur);
        }
        for i in 0..n {
            if used[i] {
                continue;
            }
            used[i] = true;
            cur.push(i);
            if rec(cur, used, n, f) {
                return true;
            }
            cur.pop();
            used[i] = false;
        }
        false
    }
    rec(&mut Vec::new(), &mut vec![false; n], n, f);
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FactorNcContext {
    /// `_mask_nc(eq, name)`: replace the noncommutative objects of `eq`
    /// (other than symbols, sums, products and powers) by noncommutative
    /// dummies; a single noncommutative object or symbol becomes a
    /// commutative dummy instead.
    fn mask_nc(&self, eq: &Expr, name: Option<&str>) -> Result<MaskNc>;
    /// `factor_nc(expr)`.
    fn factor_nc_pub(&self, e: &Expr) -> Result<Expr>;
    /// `factor_nc(expr)`: `factor` for a noncommutative `f` whose
    /// polification failed.
    fn factor_nc(&self, e: &Expr) -> Result<Expr>;
}

impl FactorNcContext for crate::Context {
    fn mask_nc(&self, eq: &Expr, name: Option<&str>) -> Result<MaskNc> {
        if ask(eq, Fact::Commutative) == Some(true) {
            return Ok(MaskNc {
                expr: eq.clone(),
                reps: vec![],
                nc_syms: vec![],
            });
        }
        let name = name.unwrap_or("mask");
        let mut count = 0usize;
        let mut dummy = |nc: bool| {
            let n = format!("{name}{count}");
            count += 1;
            let given: &[(crate::assume::Fact, bool)] = if nc {
                &[(crate::assume::Fact::Commutative, false)]
            } else {
                &[]
            };
            self.dummy(Some(&n), given, None)
        };
        let mut nc_obj: Vec<Expr> = vec![];
        let mut nc_syms: Vec<Expr> = vec![];
        // preorder_traversal(expr, keys=default_sort_key)
        fn walk(a: &Expr, nc_obj: &mut Vec<Expr>, nc_syms: &mut Vec<Expr>) {
            // `_mask_nc` uses Python truth testing of is_commutative:
            // unknown (notably Boolean atoms) is masked as well as false.
            if ask(a, Fact::Commutative) != Some(true) {
                match a.node() {
                    Node::Symbol(_) => {
                        if !nc_syms.contains(a) {
                            nc_syms.push(a.clone());
                        }
                        return;
                    }
                    Node::Add(_) | Node::Mul(_) | Node::Pow(_) => {}
                    _ => {
                        if !nc_obj.contains(a) {
                            nc_obj.push(a.clone());
                        }
                        return;
                    }
                }
            }
            let mut args = sympy_args(a);
            args.sort_by_cached_key(sort_key);
            for x in &args {
                walk(x, nc_obj, nc_syms);
            }
        }
        walk(eq, &mut nc_obj, &mut nc_syms);
        let mut rep: Vec<(Expr, Expr)> = vec![];
        if nc_obj.len() == 1 && nc_syms.is_empty() {
            rep.push((nc_obj.pop().unwrap(), dummy(false)?));
        } else if nc_syms.len() == 1 && nc_obj.is_empty() {
            rep.push((nc_syms.pop().unwrap(), dummy(false)?));
        }
        nc_obj.sort_by_cached_key(sort_key);
        for n in nc_obj {
            let nc = dummy(true)?;
            rep.push((n, nc.clone()));
            nc_syms.push(nc);
        }
        let mut expr = eq.clone();
        for (old, new) in &rep {
            expr = self.subs_(&expr, old, new)?;
        }
        nc_syms.sort_by_cached_key(sort_key);
        Ok(MaskNc {
            expr,
            reps: rep.into_iter().map(|(k, v)| (v, k)).collect(),
            nc_syms,
        })
    }
    fn factor_nc_pub(&self, e: &Expr) -> Result<Expr> {
        if !self.owns(e) {
            return Err(Error::ContextMismatch);
        }
        self.factor_nc(e)
    }
    fn factor_nc(&self, e: &Expr) -> Result<Expr> {
        if crate::ext::polys::not_an_expr(e) || e.args().is_empty() {
            return Ok(e.clone());
        }
        if !matches!(e.node(), Node::Add(_)) {
            let args = sympy_args(e)
                .iter()
                .map(|a| self.factor_nc(a))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(e.node(), args);
        }
        let pe = Hints {
            deep: true,
            power_base: false,
            power_exp: true,
            mul: false,
            log: false,
            multinomial: false,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        let terms = sympy_args(e)
            .iter()
            .map(|i| self.expand_with(i, &pe))
            .collect();
        let expr = self.add_(terms);
        let m = self.mask_nc(&expr, None)?;
        if !m.reps.is_empty() {
            let f = crate::ext::polys::polys().factor(self, &m.expr, &[])?;
            return self.subs_pairs(&f, &m.reps);
        }
        let nc_symbols = m.nc_syms;
        let mut args: Vec<(Vec<Expr>, Vec<Expr>)> = self
            .make_add_args(&expr)
            .iter()
            .map(|a| self.args_cnc_split(a))
            .collect();
        let one = self.one();
        let (mut g, mut l, mut r) = (one.clone(), one.clone(), one.clone());
        let mut c = one.clone();
        let mut hit = false;
        for (i, a) in args.iter().enumerate() {
            if i == 0 {
                c = self.raw_mul(a.0.clone());
            } else if !a.0.is_empty() {
                c = crate::ext::polys::polys().gcd(self, &c, &self.raw_mul(a.0.clone()), &[])?;
            } else {
                c = one.clone();
            }
        }
        if !c.is_one() {
            hit = true;
            let (cc, gg) = self.as_coeff_mul(&c);
            c = cc.expr(self);
            g = gg;
            if !g.is_one() {
                for a in args.iter_mut() {
                    let q = self.div_(&self.raw_mul(a.0.clone()), &g);
                    a.0 = self.make_mul_args(&q);
                }
            }
            for a in args.iter_mut() {
                if a.0.is_empty() {
                    a.0 = vec![self.div_(&one, &c)];
                } else {
                    a.0[0] = self.div_(&a.0[0], &c);
                }
            }
        }
        // left and right common factors (or powers of a common base)
        for right in [false, true] {
            let at = |v: &Vec<Expr>| -> usize { if right { v.len() - 1 } else { 0 } };
            let mut n: Vec<Expr> = vec![];
            let mut completed = true;
            for i in 0..args.len() {
                if i == 0 {
                    n = args[0].1.clone();
                } else {
                    n = common_affix(&n, &args[i].1, right);
                }
                if n.is_empty() {
                    completed = false;
                    if args[0].1.is_empty() {
                        break;
                    }
                    let (b, e0) = self.as_base_exp(&args[0].1[at(&args[0].1)]);
                    let Some(mut e) = e0.as_number().and_then(|n| n.as_integer()).cloned() else {
                        break;
                    };
                    let mut ok = true;
                    for t in &args {
                        if t.1.is_empty() {
                            ok = false;
                            break;
                        }
                        let (bt, et) = self.as_base_exp(&t.1[at(&t.1)]);
                        match et.as_number().and_then(|n| n.as_integer()).cloned() {
                            Some(et) if bt == b => {
                                if et < e {
                                    e = et;
                                }
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        hit = true;
                        let ee = self.number(crate::number::Number::Integer(e.clone()));
                        let p = self.pow_(&b, &ee);
                        let il = self.pow_(&b, &self.neg_(&ee));
                        for t in args.iter_mut() {
                            let k = at(&t.1);
                            t.1[k] = if right {
                                self.mul_(vec![t.1[k].clone(), il.clone()])
                            } else {
                                self.mul_(vec![il.clone(), t.1[k].clone()])
                            };
                        }
                        if right {
                            r = p;
                        } else {
                            l = p;
                        }
                    }
                    break;
                }
            }
            if completed {
                hit = true;
                let lenn = n.len();
                let p = self.mul_(n);
                for t in args.iter_mut() {
                    if right {
                        let k = t.1.len() - lenn;
                        t.1.truncate(k);
                    } else {
                        t.1.drain(..lenn);
                    }
                }
                if right {
                    r = p;
                } else {
                    l = p;
                }
            }
        }
        let mid = if hit {
            self.add_(
                args.iter()
                    .map(|(cc, nc)| self.mul_(vec![self.mul_(cc.clone()), self.mul_(nc.clone())]))
                    .collect(),
            )
        } else {
            expr.clone()
        };
        let mut syms = nc_symbols;
        syms.sort_by_cached_key(sort_key);
        let mut rep1 = vec![];
        for n in syms {
            rep1.push((n, self.dummy(None, &[], None)?));
        }
        let mut unrep1: Vec<(Expr, Expr)> =
            rep1.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
        unrep1.reverse();
        let m2 = self.mask_nc(&self.subs_pairs(&mid, &rep1)?, None)?;
        let f = crate::ext::polys::polys().factor(self, &m2.expr, &[])?;
        let mut new_mid = self.powsimp(&f, false, Combine::All, false);
        new_mid = self.subs_pairs(&new_mid, &m2.reps)?;
        new_mid = self.subs_pairs(&new_mid, &unrep1)?;
        let gl = |x: Expr| self.mul_(vec![g.clone(), l.clone(), x, r.clone()]);
        // The factors are those for commuting symbols: `A*B - B*A` is 0 there.
        let pem = Hints {
            deep: true,
            power_base: false,
            power_exp: true,
            mul: true,
            log: false,
            multinomial: true,
            basic: false,
            complex: false,
            trig: false,
            force: false,
            factor: false,
        };
        let target = || self.expand_with(&self.div_(&expr, &c), &pem);
        if let Node::Pow(_) = new_mid.node() {
            let power = gl(new_mid.clone());
            if self.expand_with(&power, &pem) == target() {
                return Ok(self.keep_coeff(&c, &power));
            }
        }
        if let Node::Mul(_) = new_mid.node() {
            let mut cfac = vec![];
            let mut ncfac = vec![];
            for f in sympy_args(&new_mid) {
                if commutes(&f) {
                    cfac.push(f);
                } else {
                    let (b, e) = self.as_base_exp(&f);
                    match e
                        .as_number()
                        .and_then(|n| n.as_integer())
                        .and_then(|k| k.to_i64())
                    {
                        Some(k) => {
                            for _ in 0..k.max(0) {
                                ncfac.push(b.clone());
                            }
                        }
                        None => ncfac.push(f),
                    }
                }
            }
            if ncfac.len() > 8 {
                return Err(Error::Unsupported(
                    "factor_nc with more than 8 noncommutative factors".into(),
                ));
            }
            let pre_mid = self.mul_(vec![g.clone(), self.mul_(cfac), l.clone()]);
            let target = target();
            let mut found = None;
            permutations(ncfac.len(), &mut |perm| {
                let s: Vec<Expr> = perm.iter().map(|&i| ncfac[i].clone()).collect();
                let ok = self.mul_(vec![pre_mid.clone(), self.mul_(s), r.clone()]);
                if self.expand_with(&ok, &pem) == target {
                    found = Some(ok);
                    return true;
                }
                false
            });
            if let Some(ok) = found {
                return Ok(self.keep_coeff(&c, &ok));
            }
        }
        Ok(self.keep_coeff(&c, &gl(mid)))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FactorNcContextInternal {
    /// `expr.subs(pairs)`, applied in turn.
    fn subs_pairs(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr>;
}

impl FactorNcContextInternal for crate::Context {
    fn subs_pairs(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        let mut e = e.clone();
        for (old, new) in pairs {
            e = self.subs_(&e, old, new)?;
        }
        Ok(e)
    }
}
