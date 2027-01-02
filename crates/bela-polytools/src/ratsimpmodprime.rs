//! `ratsimpmodprime(expr, G, *gens, quick, polynomial, **args)` from
//! `sympy/simplify/ratsimp.py`: a rational function simplified modulo the
//! prime ideal with Groebner basis `G`, by looking for numerators and
//! denominators of least total degree (Monagan and Pearce, the second
//! algorithm), and `reduced`'s remainder it is built on.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::domain::Dom;
use bela_polys::orderings::MonomialOrder;
use bela_polys::rings::{PolyRing, SPoly};

use crate::Result;
use crate::error::Error;
use crate::expr::{Expr, Node};
use crate::ext::solve::{SolveFlags, SolveOutput};
use crate::options::PolyOpts;
use crate::poly::{Poly, poly_err};

/// A candidate of `_ratsimpmodprime`: `(c_hat, d_hat, S, Cs + Ds)`.
type Candidate = (Expr, Expr, Vec<Expr>, Vec<Expr>);

/// The fixed data of one `ratsimpmodprime` call.
pub(crate) struct Rmp<'a> {
    gens: &'a [Expr],
    lms: &'a [Vec<usize>],
    g: &'a [Expr],
    order: MonomialOrder,
    quick: bool,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RatsimpmodprimeContext {
    /// `reduced(f, G, *gens, order=order)[1]`: the remainder of `f` modulo
    /// `G` (over the field of the domain, retracted to the ring when it
    /// lies in it).
    fn reduced_remainder(
        &self,
        f: &Expr,
        g: &[Expr],
        gens: &[Expr],
        order: MonomialOrder,
    ) -> Result<Expr>;
    /// `ratsimpmodprime(expr, G, *gens, quick=quick, polynomial=polynomial,
    /// order=order, domain=domain)`.
    fn ratsimpmodprime(
        &self,
        expr: &Expr,
        g: &[Expr],
        opts: &PolyOpts,
        order: MonomialOrder,
        quick: bool,
        polynomial: bool,
    ) -> Result<Expr>;
}

impl RatsimpmodprimeContext for crate::Context {
    fn reduced_remainder(
        &self,
        f: &Expr,
        g: &[Expr],
        gens: &[Expr],
        order: MonomialOrder,
    ) -> Result<Expr> {
        let mut exprs = vec![f.clone()];
        exprs.extend_from_slice(g);
        let Some(polys) = self.parallel_poly_from_expr_api(&exprs, &PolyOpts::with_gens(gens))?
        else {
            return Err(Error::Polynomial(
                "ComputationFailed: reduced(f, G) failed without generators".into(),
            ));
        };
        let dom = polys[0].dom.clone();
        let retract = !dom.is_field() && dom.has_assoc_field();
        let k = if retract {
            dom.get_field()
        } else {
            dom.clone()
        };
        let gens = polys[0].gens.clone();
        let r = self.rmp_ring(&gens, &k, order);
        let to = |p: &Poly| -> Result<SPoly> {
            let p = self.poly_set_domain(p, &k)?;
            Ok(SPoly::from_dense(&r, &p.rep))
        };
        let fs = to(&polys[0])?;
        let gs = polys[1..].iter().map(to).collect::<Result<Vec<_>>>()?;
        let (_, rem) = fs.div_many(&gs).map_err(poly_err)?;
        let mut rem = Poly {
            rep: rem.to_dense(),
            gens,
            dom: k,
        };
        if retract {
            if let Ok(p) = self.poly_set_domain(&rem, &dom) {
                rem = p;
            }
        }
        Ok(self.poly_as_expr(&rem))
    }
    fn ratsimpmodprime(
        &self,
        expr: &Expr,
        g: &[Expr],
        opts: &PolyOpts,
        order: MonomialOrder,
        quick: bool,
        polynomial: bool,
    ) -> Result<Expr> {
        self.check(expr)?;
        self.check_all(g)?;
        let canc = self.cancel(expr, &[])?;
        let (num, denom) = self.as_numer_denom(&canc);
        let mut exprs = vec![num.clone(), denom.clone()];
        exprs.extend_from_slice(g);
        let Some(polys) = self.parallel_poly_from_expr_api(&exprs, opts)? else {
            return Ok(expr.clone());
        };
        let domain = polys[0].dom.clone();
        if !domain.has_assoc_field() {
            return Err(Error::Polynomial(format!(
                "DomainError: Cannot compute rational simplification over {domain:?}"
            )));
        }
        let field = domain.get_field();
        let gens = polys[0].gens.clone();
        if gens.iter().any(|g| matches!(g.node(), Node::Pow(_))) {
            // `sqrt(y)*sqrt(y)` is `y` as an expression, which is no longer a
            // polynomial in the generator `sqrt(y)`: symbols stand for such
            // generators.
            let symbols = gens
                .iter()
                .map(|g| match g.node() {
                    Node::Pow(_) => self.dummy(Some("g"), &[], None),
                    _ => Ok(g.clone()),
                })
                .collect::<Result<Vec<_>>>()?;
            let renamed: Vec<Expr> = polys
                .iter()
                .map(|p| {
                    let mut p = p.clone();
                    p.gens.clone_from(&symbols);
                    self.poly_as_expr(&p)
                })
                .collect();
            let options = PolyOpts {
                gens: symbols.clone(),
                ..opts.clone()
            };
            let quotient = self.div_(&renamed[0], &renamed[1]);
            let reduced =
                self.ratsimpmodprime(&quotient, &renamed[2..], &options, order, quick, polynomial)?;
            let back: Vec<(Expr, Expr)> = symbols.into_iter().zip(gens).collect();
            return Ok(self.xreplace_pairs_pub(&reduced, &back));
        }
        // compute only once
        let lms: Vec<Vec<usize>> = polys[2..]
            .iter()
            .map(|p| {
                let r = self.rmp_ring(&gens, &p.dom, order);
                SPoly::from_dense(&r, &p.rep).lm()
            })
            .collect();
        // preprocessing
        let num = self.reduced_remainder(&num, g, &gens, order)?;
        let denom = self.reduced_remainder(&denom, g, &gens, order)?;
        if polynomial {
            return self.cancel(&self.div_(&num, &denom), &[]);
        }
        let fopts = PolyOpts {
            gens: gens.clone(),
            domain: Some(field.clone()),
            ..PolyOpts::default()
        };
        let a = self.poly_new_opts(&num, &fopts)?;
        let b = self.poly_new_opts(&denom, &fopts)?;
        let mut tested: Vec<(i64, i64)> = vec![];
        let mut st = Rmp {
            gens: &gens,
            lms: &lms,
            g,
            order,
            quick,
        };
        let (mut c, mut d, allsol) = self.rmp_inner(&mut st, &mut tested, &a, &b, vec![], 0, 0)?;
        if !quick && !allsol.is_empty() {
            let mut best: Option<(usize, Expr, Expr)> = None;
            for (c_hat, d_hat, s, unknowns) in allsol {
                let sol = self.rmp_solve(&s, &unknowns, false)?;
                let c2 = self.subs_dict(&c_hat, &sol)?;
                let d2 = self.subs_dict(&d_hat, &sol)?;
                let pc = self.poly_new(&c2, &gens, None)?;
                let pd = self.poly_new(&d2, &gens, None)?;
                let n = self.poly_as_dict(&pc).len() + self.poly_as_dict(&pd).len();
                if best.as_ref().is_none_or(|(m, _, _)| n < *m) {
                    best = Some((n, c2, d2));
                }
            }
            if let Some((_, c2, d2)) = best {
                c = self.poly_new(&c2, &gens, None)?;
                d = self.poly_new(&d2, &gens, None)?;
            }
        }
        let (cq, dp) = if !domain.is_field() {
            let (cn, c2) = self.poly_clear_denoms(&c, true)?;
            let (dn, d2) = self.poly_clear_denoms(&d, true)?;
            c = c2;
            d = d2;
            // r = Rational(cn, dn)
            let r = self.div_(&cn, &dn);
            let (p, q) = self.as_numer_denom(&r);
            (q, p)
        } else {
            (self.one(), self.one())
        };
        let ce = self.mul_(vec![self.poly_as_expr(&c), cq]);
        let de = self.mul_(vec![self.poly_as_expr(&d), dp]);
        // (c*r.q)/(d*r.p) of Polys: their expressions divided
        let ce = self.poly_as_expr(&self.poly_new(&ce, &gens, None)?);
        let de = self.poly_as_expr(&self.poly_new(&de, &gens, None)?);
        Ok(self.div_(&ce, &de))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RatsimpmodprimeContextInternal {
    /// The ring of `gens` over `dom` with the monomial order.
    fn rmp_ring(&self, gens: &[Expr], dom: &Dom, order: MonomialOrder) -> Arc<PolyRing>;
    /// `staircase(n)`: the monomials of degree at most `n` that no leading
    /// monomial divides, degree `n` first.
    fn rmp_staircase(&self, st: &Rmp<'_>, n: usize) -> Vec<Expr>;
    /// `solve(S, unknowns, particular=True, quick=quick)` as a substitution.
    fn rmp_solve(&self, s: &[Expr], unknowns: &[Expr], quick: bool) -> Result<Vec<(Expr, Expr)>>;
    /// `_ratsimpmodprime(a, b, allsol, N, D)`.
    #[allow(clippy::too_many_arguments)]
    fn rmp_inner(
        &self,
        st: &mut Rmp<'_>,
        tested: &mut Vec<(i64, i64)>,
        a: &Poly,
        b: &Poly,
        allsol: Vec<Candidate>,
        n: i64,
        d: i64,
    ) -> Result<(Poly, Poly, Vec<Candidate>)>;
}

impl RatsimpmodprimeContextInternal for crate::Context {
    fn rmp_ring(&self, gens: &[Expr], dom: &Dom, order: MonomialOrder) -> Arc<PolyRing> {
        PolyRing::with_order(
            gens.iter().map(crate::poly::expr_gen).collect(),
            dom.clone(),
            order,
        )
    }
    fn rmp_staircase(&self, st: &Rmp<'_>, n: usize) -> Vec<Expr> {
        let mut out = vec![];
        let mut k = n;
        loop {
            if k == 0 {
                out.push(self.one());
                break;
            }
            // combinations_with_replacement(range(len(gens)), k)
            let ng = st.gens.len();
            let mut idx = vec![0usize; k];
            loop {
                let mut m = vec![0usize; ng];
                for &i in &idx {
                    m[i] += 1;
                }
                let divisible = st.lms.iter().any(|l| l.iter().zip(&m).all(|(a, b)| a <= b));
                if !divisible {
                    let factors = st
                        .gens
                        .iter()
                        .zip(&m)
                        .map(|(g, e)| self.pow_(g, &self.int(*e as i64)))
                        .collect();
                    out.push(self.mul_(factors));
                }
                // next combination
                let mut p = k;
                while p > 0 && idx[p - 1] == ng - 1 {
                    p -= 1;
                }
                if p == 0 {
                    break;
                }
                let v = idx[p - 1] + 1;
                for q in idx.iter_mut().skip(p - 1) {
                    *q = v;
                }
            }
            k -= 1;
        }
        out
    }
    fn rmp_solve(&self, s: &[Expr], unknowns: &[Expr], quick: bool) -> Result<Vec<(Expr, Expr)>> {
        let flags = SolveFlags {
            particular: true,
            quick: Some(quick),
            ..SolveFlags::default()
        };
        let (s, unknowns) = (s.to_vec(), unknowns.to_vec());
        let out = match crate::ext::solve::solve(self, s, false, unknowns, true, flags) {
            Ok(out) => out,
            // No shorter form of these degrees is known.
            Err(crate::Error::NotImplemented(_)) => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        Ok(match out {
            SolveOutput::Dict(d) => d,
            SolveOutput::Dicts(v) => v.into_iter().next().unwrap_or_default(),
            _ => vec![],
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn rmp_inner(
        &self,
        st: &mut Rmp<'_>,
        tested: &mut Vec<(i64, i64)>,
        a: &Poly,
        b: &Poly,
        mut allsol: Vec<Candidate>,
        mut n: i64,
        mut d: i64,
    ) -> Result<(Poly, Poly, Vec<Candidate>)> {
        let (mut c, mut dd) = (a.clone(), b.clone());
        let mut steps = 0i64;
        let tdeg = |p: &Poly| -> i64 {
            self.poly_as_dict(p)
                .iter()
                .map(|(m, _)| m.iter().sum::<usize>() as i64)
                .max()
                .unwrap_or(0)
        };
        let maxdeg = tdeg(a) + tdeg(b);
        let bound = if st.quick { maxdeg - 1 } else { maxdeg };
        let gens = st.gens.to_vec();
        while n + d <= bound {
            if tested.contains(&(n, d)) {
                break;
            }
            tested.push((n, d));
            let m1 = self.rmp_staircase(st, n as usize);
            let m2 = self.rmp_staircase(st, d as usize);
            let cs = (0..m1.len())
                .map(|i| self.dummy(Some(&format!("c{i}")), &[], None))
                .collect::<Result<Vec<_>>>()?;
            let ds = (0..m2.len())
                .map(|i| self.dummy(Some(&format!("d{i}")), &[], None))
                .collect::<Result<Vec<_>>>()?;
            let mut ngs = cs.clone();
            ngs.extend(ds.iter().cloned());
            let c_hat = self.add_(
                cs.iter()
                    .zip(&m1)
                    .map(|(k, m)| self.mul_(vec![k.clone(), m.clone()]))
                    .collect(),
            );
            let d_hat = self.add_(
                ds.iter()
                    .zip(&m2)
                    .map(|(k, m)| self.mul_(vec![k.clone(), m.clone()]))
                    .collect(),
            );
            let mut allgens = gens.clone();
            allgens.extend(ngs.iter().cloned());
            let e = self.sub_(
                &self.expand_(&self.mul_(vec![self.poly_as_expr(a), d_hat.clone()])),
                &self.expand_(&self.mul_(vec![self.poly_as_expr(b), c_hat.clone()])),
            );
            let r = self.reduced_remainder(&e, st.g, &allgens, st.order)?;
            // Poly(r, gens=opt.gens).coeffs()
            let rp = self.poly_new(&r, &gens, None)?;
            let s: Vec<Expr> = self
                .poly_terms(&rp)
                .into_iter()
                .map(|(_, k)| k)
                .filter(|k| !k.is_zero())
                .collect();
            let sol = self.rmp_solve(&s, &ngs, true)?;
            if !sol.is_empty() && !sol.iter().all(|(_, v)| v.is_zero()) {
                let ones: Vec<(Expr, Expr)> = ngs.iter().map(|k| (k.clone(), self.one())).collect();
                let c2 = self.subs_dict(&self.subs_dict(&c_hat, &sol)?, &ones)?;
                let d2 = self.subs_dict(&self.subs_dict(&d_hat, &sol)?, &ones)?;
                c = self.poly_new(&c2, &gens, None)?;
                dd = self.poly_new(&d2, &gens, None)?;
                if self.poly_is_zero(&dd) {
                    return Err(Error::InvalidArgument("Ideal not prime?".into()));
                }
                allsol.push((c_hat, d_hat, s, ngs));
                if n + d != maxdeg {
                    let last = allsol.pop().expect("pushed");
                    allsol = vec![last];
                }
                break;
            }
            steps += 1;
            n += 1;
            d += 1;
        }
        if steps > 0 {
            let (c2, d2, a2) = self.rmp_inner(st, tested, &c, &dd, allsol, n, d - steps)?;
            let (c3, d3, a3) = self.rmp_inner(st, tested, &c2, &d2, a2, n - steps, d)?;
            return Ok((c3, d3, a3));
        }
        Ok((c, dd, allsol))
    }
}
