//! `unrad(eq, *syms)` from `sympy/solvers/solvers.py`: an equation with
//! the radicals in `syms` removed, `eq = 0` implying the result `= 0`,
//! with the change of variable used (`cov`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_simplify::prelude::FactorContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::assume::Fact;
use crate::build::sqrtdenest::sqrt_depth;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::hash::ExprSet;
use crate::number::{Integer, Number};
use crate::util::{has, is_add, is_mul};

/// The result of `unrad`: the equation and the change of variable
/// `(p, p_eq)` (`p_eq = 0` relating `p` to the original symbol).
#[derive(Clone, Debug)]
pub struct Unrad {
    pub eq: Expr,
    pub cov: Option<(Expr, Expr)>,
}

/// The flags threaded through the recursion.
#[derive(Clone, Default)]
pub(crate) struct Flags {
    cov: Vec<Expr>,
    n: Option<usize>,
    rpt: usize,
    take_syms: Option<ExprSet>,
    reverse: bool,
}

fn not_impl(m: &str) -> Error {
    Error::NotImplemented(m.into())
}

fn is_power_of_two(n: &Integer) -> bool {
    let b = n.to_big();
    b > num_bigint::BigInt::from(0) && (&b & (&b - 1u32)) == num_bigint::BigInt::from(0)
}

fn same_set(a: &[Expr], b: &[Expr]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnradContext {
    /// `unrad(eq, *syms)`: `None` when there is nothing to remove.
    fn unrad(&self, eq: &Expr, syms: &[Expr]) -> Result<Option<Unrad>>;
    /// `unrad(eq, *syms, _reverse=reverse)`: with `reverse`, the two
    /// radical terms of a non-power-of-two lcm are tried in the other order
    /// first.
    fn unrad_reverse(&self, eq: &Expr, syms: &[Expr], reverse: bool) -> Result<Option<Unrad>>;
}

impl UnradContext for crate::Context {
    fn unrad(&self, eq: &Expr, syms: &[Expr]) -> Result<Option<Unrad>> {
        self.unrad_reverse(eq, syms, false)
    }
    fn unrad_reverse(&self, eq: &Expr, syms: &[Expr], reverse: bool) -> Result<Option<Unrad>> {
        self.check(eq)?;
        let mut flags = Flags {
            reverse,
            ..Flags::default()
        };
        self.unrad_(eq, syms, &mut flags)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait UnradContextInternal {
    /// `_Q(pow)`: the denominator of the leading rational of the exponent.
    fn unrad_q(&self, p: &Expr) -> Integer;
    /// `_take(d)`: whether some factor is a radical with a symbol of
    /// interest.
    fn unrad_take(&self, d: &Expr, syms: &ExprSet) -> bool;
    fn unrad_rads_bases_lcm(&self, gens: &[Expr]) -> (Vec<Expr>, Vec<Expr>, Integer);
    /// `_cov(p, e)`.
    fn unrad_cov(&self, flags: &mut Flags, p: &Expr, e: &Expr) -> Result<()>;
    /// `_canonical(eq, cov)`.
    fn unrad_canonical(&self, eq: &Expr, cov: &[Expr]) -> Result<Unrad>;
    fn unrad_(&self, eq: &Expr, syms: &[Expr], flags: &mut Flags) -> Result<Option<Unrad>>;
    /// The unradicalized form of `a*root(A, 3) + b*root(B, 3) + others = c`.
    #[allow(clippy::many_single_char_names)]
    fn unrad_zz(
        &self,
        a: &Expr,
        aa: &Expr,
        b: &Expr,
        bb: &Expr,
        c: &Expr,
        d: &Expr,
    ) -> Result<Expr>;
}

impl UnradContextInternal for crate::Context {
    fn unrad_q(&self, p: &Expr) -> Integer {
        let (_, e) = self.as_base_exp(p);
        let (c, _) = self.as_coeff_mul(&e);
        match self.coeff_times(&c, &self.one()).as_number() {
            Some(n @ (Number::Integer(_) | Number::Rational(_))) => {
                n.as_fraction().map(|(_, q)| q).unwrap_or(Integer::from(1))
            }
            _ => Integer::from(1),
        }
    }
    fn unrad_take(&self, d: &Expr, syms: &ExprSet) -> bool {
        for p in self.make_mul_args(d) {
            if !matches!(p.node(), Node::Pow(_)) {
                continue;
            }
            if self.unrad_q(&p).is_one() {
                continue;
            }
            let fs = self.free_symbols(&p);
            if fs.iter().any(|s| syms.contains(s)) {
                return true;
            }
        }
        false
    }
    fn unrad_rads_bases_lcm(&self, gens: &[Expr]) -> (Vec<Expr>, Vec<Expr>, Integer) {
        let mut lcm = Integer::from(1);
        let mut rads: Vec<Expr> = vec![];
        let mut bases: Vec<Expr> = vec![];
        for g in gens {
            let q = self.unrad_q(g);
            if !q.is_one() {
                if !rads.contains(g) {
                    rads.push(g.clone());
                }
                let d = lcm.gcd(&q);
                lcm = Integer::from_big(lcm.to_big() * q.to_big() / d.to_big());
                let b = self.as_base_exp(g).0;
                if !bases.contains(&b) {
                    bases.push(b);
                }
            }
        }
        (rads, bases, lcm)
    }
    fn unrad_cov(&self, flags: &mut Flags, p: &Expr, e: &Expr) -> Result<()> {
        if flags.cov.is_empty() {
            flags.cov = vec![p.clone(), e.clone()];
            return Ok(());
        }
        let (oldp, olde) = (flags.cov[0].clone(), flags.cov[1].clone());
        let poly = self.poly_new(e, std::slice::from_ref(p), None)?;
        let deg = self.poly_degree(&poly, 0);
        if matches!(deg, Some(1 | 2)) {
            let s = self.vsolve(e, p)?;
            let Some(s0) = s.first() else {
                return Err(not_impl("no solution for the change of variable"));
            };
            flags.cov = vec![p.clone(), self.subs(&olde, &oldp, s0)?];
            Ok(())
        } else {
            Err(not_impl(""))
        }
    }
    fn unrad_canonical(&self, eq: &Expr, cov: &[Expr]) -> Result<Unrad> {
        let mut eq = eq.clone();
        let mut cov = cov.to_vec();
        if !cov.is_empty() {
            let (p, e) = (cov[0].clone(), cov[1].clone());
            let name = match p.node() {
                Node::Symbol(s) => s.name().to_string(),
                _ => "p".into(),
            };
            let d = self.dummy(Some(&name), &[], None)?;
            eq = self.xreplace1(&eq, &p, &d);
            cov = vec![self.xreplace1(&p, &p, &d), self.xreplace1(&e, &p, &d)];
        }
        let num = self.as_numer_denom(&eq).0;
        eq = self.factor_terms_opts(&self.mexpand_rec(&num), false, true, false, true)?;
        if is_mul(&eq) {
            let mut args = vec![];
            for f in crate::order::sympy_args(&eq) {
                if crate::assume::is_number(&f) {
                    continue;
                }
                match f.node() {
                    Node::Pow([b, _]) => args.push(b.clone()),
                    _ => args.push(f),
                }
            }
            eq = self.mul(args)?;
        }
        let mut margs = self.make_mul_args(&eq);
        let mut changed = false;
        for m in margs.iter_mut() {
            if self.could_extract_minus_sign(m) {
                *m = self.neg(m)?;
                changed = true;
            }
        }
        if changed {
            eq = self.mul_unevaluated(margs)?;
        }
        Ok(Unrad {
            eq,
            cov: if cov.is_empty() {
                None
            } else {
                Some((cov[0].clone(), cov[1].clone()))
            },
        })
    }
    fn unrad_(&self, eq: &Expr, syms: &[Expr], flags: &mut Flags) -> Result<Option<Unrad>> {
        let mut eq = match eq.node() {
            Node::Compound(crate::Compound::Equality, a) => self.sub(&a[0], &a[1])?,
            _ if !crate::build::logic::is_expr(eq) => return Ok(None),
            _ => eq.clone(),
        };
        let nwas = flags.n;
        let mut rpt = flags.rpt;
        eq = self.factor_terms_opts(&eq, true, true, false, true)?;
        eq = self.powdenest(&eq);
        eq = self.as_numer_denom(&eq).0;
        eq = self.mexpand_rec(&eq);
        if crate::assume::is_number(&eq) {
            return Ok(None);
        }
        let mut syms: ExprSet = if syms.is_empty() {
            self.free_symbols(&eq)
        } else {
            syms.iter().cloned().collect()
        };
        let take = |e: &Expr, syms: &ExprSet| match &flags.take_syms {
            Some(t) => self.unrad_take(e, t),
            None => self.unrad_take(e, syms),
        };
        // Expr.as_poly catches PolynomialError/GeneratorsNeeded and returns
        // None. SymPy then accesses .gens without a None check. Keep that
        // dispatch boundary: other polynomial-construction failures propagate.
        let poly = self
            .as_poly_opt(&eq, &[])?
            .ok_or_else(|| Error::Attribute("'NoneType' object has no attribute 'gens'".into()))?;
        let gens: Vec<Expr> = poly
            .gens
            .iter()
            .filter(|g| take(g, &syms))
            .cloned()
            .collect();
        if gens.is_empty() {
            return Ok(None);
        }
        let poly = match self.poly_new(&eq, &gens, None) {
            Ok(p) => p,
            Err(Error::Polynomial(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        if gens
            .iter()
            .any(|g| syms.iter().any(|s| has(&self.as_base_exp(g).1, s)))
        {
            return Ok(None);
        }
        let (rads, mut bases, lcm) = self.unrad_rads_bases_lcm(&poly.gens);
        let covsym = self.dummy(Some("p"), &[(Fact::Nonnegative, true)], None)?;
        let mut newsyms = ExprSet::default();
        for r in &rads {
            for s in self.free_symbols(r) {
                if syms.contains(&s) {
                    newsyms.insert(s);
                }
            }
        }
        if newsyms != syms {
            syms = newsyms;
        }
        let pe = self.poly_as_expr(&poly);
        let mut groups: Vec<(Vec<usize>, Vec<Expr>)> = vec![(vec![], vec![])];
        for t in self.make_add_args(&pe) {
            let key = if take(&t, &syms) {
                let tp = self.poly_new(&t, &[], None)?;
                let mut k: Vec<usize> = tp
                    .gens
                    .iter()
                    .filter_map(|g| rads.iter().position(|r| r == g))
                    .collect();
                k.sort_unstable();
                k
            } else {
                vec![]
            };
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => v.push(t),
                None => groups.push((key, vec![t])),
            }
        }
        let others = self.add(groups.remove(0).1)?;
        let mut rterms: Vec<Expr> = groups
            .into_iter()
            .map(|(_, v)| self.add(v))
            .collect::<Result<_>>()?;
        crate::order::ordered(&mut rterms);
        rterms.reverse();
        let mut ok = false;
        let depth = sqrt_depth(&eq);
        let two = Integer::from(2);
        let three = Integer::from(3);
        let int = |i: &Integer| self.integer(i.clone());
        let lcm_e = int(&lcm);
        let pow = |e: &Expr, n: &Expr| self.pow(e, n);
        if rterms.len() == 1 && !(is_add(&rterms[0]) && lcm > two) {
            eq = self.sub(
                &pow(&rterms[0], &lcm_e)?,
                &pow(&self.neg(&others)?, &lcm_e)?,
            )?;
            ok = true;
        } else {
            if rterms.len() == 1 && is_add(&rterms[0]) {
                rterms = crate::order::sympy_args(&rterms[0]);
            }
            if bases.len() == 1 {
                let b = bases.pop().unwrap();
                let mut xs: Vec<Expr> = if syms.len() > 1 {
                    self.free_symbols(&b).into_iter().collect()
                } else {
                    syms.iter().cloned().collect()
                };
                crate::order::ordered(&mut xs);
                let x = xs[0].clone();
                let c = self.sub(&pow(&covsym, &lcm_e)?, &b)?;
                match self.vsolve(&c, &x) {
                    Ok(inv) if !inv.is_empty() => {
                        let e1 = self.subs(&pe, &b, &pow(&covsym, &lcm_e)?)?;
                        let e2 = self.subs(&e1, &x, &inv[0])?;
                        self.unrad_cov(flags, &covsym, &c)?;
                        return self.unrad_canonical(&e2, &flags.cov.clone()).map(Some);
                    }
                    Ok(_) | Err(Error::NotImplemented(_)) => {}
                    Err(e) => return Err(e),
                }
            }
            if rterms.len() == 2 {
                if others.is_zero() {
                    eq = self.sub(
                        &pow(&rterms[0], &lcm_e)?,
                        &pow(&self.neg(&rterms[1])?, &lcm_e)?,
                    )?;
                    ok = true;
                } else if !is_power_of_two(&lcm) {
                    let (mut r0, mut r1) = (rterms[0].clone(), rterms[1].clone());
                    if flags.reverse {
                        std::mem::swap(&mut r0, &mut r1);
                    }
                    let gens_of =
                        |e: &Expr| -> Result<Vec<Expr>> { Ok(self.poly_new(e, &[], None)?.gens) };
                    let mut i0 = self.unrad_rads_bases_lcm(&gens_of(&r0)?);
                    let mut i1 = self.unrad_rads_bases_lcm(&gens_of(&r1)?);
                    'rev: for reverse in 0..2 {
                        if reverse == 1 {
                            std::mem::swap(&mut i0, &mut i1);
                            std::mem::swap(&mut r0, &mut r1);
                        }
                        let rads1 = self.mul(i1.0.clone())?;
                        let lcm1 = int(&i1.2);
                        let t1 = pow(&rads1, &lcm1)?;
                        let c = self.sub(&pow(&covsym, &lcm1)?, &t1)?;
                        let mut xs: Vec<Expr> = syms.iter().cloned().collect();
                        crate::order::ordered(&mut xs);
                        for x in xs {
                            let attempt = (|| -> Result<()> {
                                let sol = self.vsolve(&c, &x)?;
                                if sol.is_empty() {
                                    return Err(not_impl(""));
                                }
                                // What stands beside the radical holds the
                                // symbol too.
                                let there = |e: &Expr| self.subs(e, &x, &sol[0]);
                                let neweq = self.add([
                                    there(&r0)?,
                                    self.mul([covsym.clone(), there(&self.div(&r1, &rads1)?)?])?,
                                    there(&others)?,
                                ])?;
                                let mut sub = Flags::default();
                                match self.unrad_(
                                    &neweq,
                                    std::slice::from_ref(&covsym),
                                    &mut sub,
                                )? {
                                    Some(u) => {
                                        eq = u.eq;
                                        match u.cov {
                                            Some((newp, newc)) => {
                                                let s = self.vsolve(&newc, &covsym)?;
                                                let Some(s0) = s.first() else {
                                                    return Err(not_impl(""));
                                                };
                                                let cc = self.subs(&c, &covsym, s0)?;
                                                self.unrad_cov(flags, &newp, &cc)?;
                                            }
                                            None => self.unrad_cov(flags, &covsym, &c)?,
                                        }
                                    }
                                    None => {
                                        eq = neweq;
                                        self.unrad_cov(flags, &covsym, &c)?;
                                    }
                                }
                                Ok(())
                            })();
                            match attempt {
                                Ok(()) => {
                                    ok = true;
                                    break 'rev;
                                }
                                Err(Error::NotImplemented(_)) => {
                                    if reverse == 1 {
                                        return Err(not_impl(
                                            "no successful change of variable found",
                                        ));
                                    }
                                }
                                Err(e) => return Err(e),
                            }
                        }
                    }
                }
            } else if rterms.len() == 3 {
                let mut info: Vec<(Vec<Expr>, Vec<Expr>, Integer)> = vec![];
                for r in &rterms {
                    let g = self.poly_new(r, &[], None)?.gens;
                    info.push(self.unrad_rads_bases_lcm(&g));
                }
                if info[0].2 != three {
                    let i = info.remove(0);
                    info.push(i);
                    let r = rterms.remove(0);
                    rterms.push(r);
                } else if info[1].2 != three {
                    let i = info.remove(1);
                    info.push(i);
                    let r = rterms.remove(1);
                    rterms.push(r);
                }
                if info[0].2 == three && info[1].2 == three {
                    if !same_set(&info[1].1, &info[2].1) {
                        info.swap(0, 1);
                        rterms.swap(0, 1);
                    }
                    if same_set(&info[1].1, &info[2].1) {
                        let s = self.add([rterms[1].clone(), rterms[2].clone(), others.clone()])?;
                        eq = self.add([pow(&rterms[0], &self.int(3))?, pow(&s, &self.int(3))?])?;
                        ok = true;
                    } else if info[2].2 < Integer::from(5) {
                        let t = |i: usize| -> Result<(Expr, Expr)> {
                            let b = self.mul(info[i].0.clone())?;
                            Ok((
                                self.cancel(&self.div(&rterms[i], &b)?, &[])?,
                                self.mul(info[i].1.clone())?,
                            ))
                        };
                        let (aa, big_a) = t(0)?;
                        let (bb, big_b) = t(1)?;
                        let cc = self.neg(&rterms[2])?;
                        eq = self.unrad_zz(&aa, &big_a, &bb, &big_b, &cc, &others)?;
                        ok = true;
                    }
                }
            }
            if !ok
                && is_power_of_two(&lcm)
                && ((others.is_zero() && rterms.len() == 4) || rterms.len() < 4)
            {
                let norm2 = |a: &Expr, b: &Expr| -> Result<Expr> {
                    let two = self.int(2);
                    self.add([
                        pow(a, &two)?,
                        pow(b, &two)?,
                        self.mul([two.clone(), a.clone(), b.clone()])?,
                    ])
                };
                match rterms.len() {
                    4 => {
                        eq = self.sub(
                            &norm2(&rterms[0], &rterms[1])?,
                            &norm2(&rterms[2], &rterms[3])?,
                        )?;
                        ok = true;
                    }
                    3 => {
                        eq = self.sub(
                            &norm2(&rterms[1], &rterms[2])?,
                            &norm2(&rterms[0], &others)?,
                        )?;
                        ok = true;
                    }
                    2 => {
                        eq = self.sub(
                            &pow(&rterms[0], &self.int(2))?,
                            &norm2(&rterms[1], &others)?,
                        )?;
                        ok = true;
                    }
                    _ => {}
                }
            }
        }
        let new_depth = if ok { sqrt_depth(&eq) } else { depth };
        rpt += 1;
        if !ok || (nwas == Some(rterms.len()) && new_depth == depth && rpt > 3) {
            return Err(not_impl("Cannot remove all radicals"));
        }
        flags.n = Some(rterms.len());
        flags.rpt = rpt;
        let sym_list: Vec<Expr> = syms.iter().cloned().collect();
        let mut sub = flags.clone();
        sub.take_syms = Some(flags.take_syms.clone().unwrap_or_else(|| syms.clone()));
        let neq = self.unrad_(&eq, &sym_list, &mut sub)?;
        flags.cov = sub.cov.clone();
        let mut cov = flags.cov.clone();
        if let Some(u) = neq {
            eq = u.eq;
            cov = match u.cov {
                Some((a, b)) => vec![a, b],
                None => vec![],
            };
        }
        self.unrad_canonical(&eq, &cov).map(Some)
    }
    #[allow(clippy::many_single_char_names)]
    fn unrad_zz(
        &self,
        a: &Expr,
        aa: &Expr,
        b: &Expr,
        bb: &Expr,
        c: &Expr,
        d: &Expr,
    ) -> Result<Expr> {
        // (c - d)*(...) as in SymPy, with the terms as (coeff, [powers of
        // A, B, a, b, c, d]).
        const TERMS: &[(i64, [u32; 6])] = &[
            (1, [3, 0, 9, 0, 0, 0]),
            (3, [2, 1, 6, 3, 0, 0]),
            (-3, [2, 0, 6, 0, 3, 0]),
            (9, [2, 0, 6, 0, 2, 1]),
            (-9, [2, 0, 6, 0, 1, 2]),
            (3, [2, 0, 6, 0, 0, 3]),
            (3, [1, 2, 3, 6, 0, 0]),
            (21, [1, 1, 3, 3, 3, 0]),
            (-63, [1, 1, 3, 3, 2, 1]),
            (63, [1, 1, 3, 3, 1, 2]),
            (-21, [1, 1, 3, 3, 0, 3]),
            (3, [1, 0, 3, 0, 6, 0]),
            (-18, [1, 0, 3, 0, 5, 1]),
            (45, [1, 0, 3, 0, 4, 2]),
            (-60, [1, 0, 3, 0, 3, 3]),
            (45, [1, 0, 3, 0, 2, 4]),
            (-18, [1, 0, 3, 0, 1, 5]),
            (3, [1, 0, 3, 0, 0, 6]),
            (1, [0, 3, 0, 9, 0, 0]),
            (-3, [0, 2, 0, 6, 3, 0]),
            (9, [0, 2, 0, 6, 2, 1]),
            (-9, [0, 2, 0, 6, 1, 2]),
            (3, [0, 2, 0, 6, 0, 3]),
            (3, [0, 1, 0, 3, 6, 0]),
            (-18, [0, 1, 0, 3, 5, 1]),
            (45, [0, 1, 0, 3, 4, 2]),
            (-60, [0, 1, 0, 3, 3, 3]),
            (45, [0, 1, 0, 3, 2, 4]),
            (-18, [0, 1, 0, 3, 1, 5]),
            (3, [0, 1, 0, 3, 0, 6]),
            (-1, [0, 0, 0, 0, 9, 0]),
            (9, [0, 0, 0, 0, 8, 1]),
            (-36, [0, 0, 0, 0, 7, 2]),
            (84, [0, 0, 0, 0, 6, 3]),
            (-126, [0, 0, 0, 0, 5, 4]),
            (126, [0, 0, 0, 0, 4, 5]),
            (-84, [0, 0, 0, 0, 3, 6]),
            (36, [0, 0, 0, 0, 2, 7]),
            (-9, [0, 0, 0, 0, 1, 8]),
            (1, [0, 0, 0, 0, 0, 9]),
        ];
        let vars = [aa, bb, a, b, c, d];
        let mut terms = vec![];
        for (k, pw) in TERMS {
            let mut f = vec![self.int(*k)];
            for (v, p) in vars.iter().zip(pw) {
                if *p > 0 {
                    f.push(self.pow(v, &self.int(i64::from(*p)))?);
                }
            }
            terms.push(self.mul(f)?);
        }
        let poly = self.add(terms)?;
        self.mul([self.sub(c, d)?, poly])
    }
}
