//! `_solve_system(exprs, symbols, **flags)`: systems, split into connected
//! components, solved as linear or polynomial systems, the rest one
//! equation at a time.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Sol, SolveFlags, single, validation};
use crate::checksol::CheckOpts;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node, Special};
use crate::hash::ExprSet;
use crate::util::has;

mod affine_steps;
mod components;

/// The connected components of the equations sharing a symbol, each in
/// increasing index order, ordered by their first equation.
fn components(syms: &[ExprSet]) -> Vec<Vec<usize>> {
    let n = syms.len();
    let mut comp: Vec<Option<usize>> = vec![None; n];
    let mut out: Vec<Vec<usize>> = vec![];
    for start in 0..n {
        if comp[start].is_some() {
            continue;
        }
        let id = out.len();
        let mut stack = vec![start];
        let mut members = vec![];
        comp[start] = Some(id);
        while let Some(i) = stack.pop() {
            members.push(i);
            for j in 0..n {
                if comp[j].is_none() && syms[i].iter().any(|s| syms[j].contains(s)) {
                    comp[j] = Some(id);
                    stack.push(j);
                }
            }
        }
        members.sort_unstable();
        out.push(members);
    }
    out
}

/// `subsets(seq, k)`: the `k`-combinations in order.
fn subsets(seq: &[Expr], k: usize) -> Vec<Vec<Expr>> {
    let mut out = vec![];
    let mut cur: Vec<Expr> = vec![];
    fn rec(seq: &[Expr], start: usize, k: usize, cur: &mut Vec<Expr>, out: &mut Vec<Vec<Expr>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..seq.len() {
            cur.push(seq[i].clone());
            rec(seq, i + 1, k, cur, out);
            cur.pop();
        }
    }
    rec(seq, 0, k, &mut cur, &mut out);
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveSystemContextInternal {
    /// `_solve_system(exprs, symbols)`: `(linear, solutions)`.
    fn solve_system(
        &self,
        exprs: &[Expr],
        symbols: &[Expr],
        flags: &SolveFlags,
    ) -> Result<(bool, Vec<Sol>)>;
    /// The equations that are neither linear nor polynomial, solved one at
    /// a time for a symbol each, updating the solutions so far.
    fn solve_failed(
        &self,
        failed: &[Expr],
        symbols: &[Expr],
        result: Vec<Sol>,
        flags: &SolveFlags,
        check: bool,
    ) -> Result<Vec<Sol>>;
    /// Whether `equation` holds with `solution`, where `zero` is what
    /// `check_candidate` says: an error if that can't be decided.
    fn holds_with(
        &self,
        equation: &Expr,
        solution: &Sol,
        zero: Option<bool>,
        symbols: &[Expr],
    ) -> Result<bool>;
    /// `g.as_poly(*symbols, extension=True)`: `None` for a polynomial
    /// error, other errors (a `TypeError` building the domain) raised.
    fn extension_poly(
        &self,
        g: &Expr,
        symbols: &[Expr],
    ) -> Result<Option<bela_polytools::poly::Poly>>;
    /// `solve_poly_system(polys, *gens)` for `Poly` arguments: as
    /// `parallel_poly_from_expr` takes them, two polys keep their domains
    /// (unified, `Poly._from_poly` then `unify`) while more are rebuilt
    /// from their expressions.
    fn solve_poly_system_of_polys(
        &self,
        polys: &[bela_polytools::poly::Poly],
        gens: &[Expr],
    ) -> Result<Option<crate::polysys::Solutions>>;
    /// `Poly.is_linear`: every term has total degree at most 1.
    fn is_linear_in(&self, g: &Expr, symbols: &[Expr]) -> bool;
}

impl SolveSystemContextInternal for crate::Context {
    fn solve_system(
        &self,
        exprs: &[Expr],
        symbols: &[Expr],
        flags: &SolveFlags,
    ) -> Result<(bool, Vec<Sol>)> {
        if exprs.is_empty() {
            return Ok((false, vec![]));
        }
        let mut flags = flags.clone();
        if flags.split {
            let syms: ExprSet = symbols.iter().cloned().collect();
            let exprsyms: Vec<ExprSet> = exprs
                .iter()
                .map(|e| {
                    self.free_symbols(e)
                        .into_iter()
                        .filter(|s| syms.contains(s))
                        .collect()
                })
                .collect();
            let comps = components(&exprsyms);
            if comps.len() > 1 {
                let mut subsols: Vec<Vec<Sol>> = vec![];
                let mut linear = true;
                for comp in &comps {
                    let sub: Vec<Expr> = comp.iter().map(|&i| exprs[i].clone()).collect();
                    let mut subsyms: Vec<Expr> = vec![];
                    for &i in comp {
                        for s in &exprsyms[i] {
                            if !subsyms.contains(s) {
                                subsyms.push(s.clone());
                            }
                        }
                    }
                    subsyms.sort_by_key(|x| symbols.iter().position(|s| s == x));
                    let mut f2 = flags.clone();
                    f2.split = false;
                    let (l, s) = self.solve_system(&sub, &subsyms, &f2)?;
                    linear = linear && l;
                    subsols.push(s);
                }
                let mut sols: Vec<Sol> = vec![vec![]];
                for sub in subsols {
                    let mut next = vec![];
                    for a in &sols {
                        for b in &sub {
                            let mut d = a.clone();
                            for (k, v) in b {
                                match d.iter_mut().find(|(x, _)| x == k) {
                                    Some(e) => e.1 = v.clone(),
                                    None => d.push((k.clone(), v.clone())),
                                }
                            }
                            next.push(d);
                        }
                    }
                    sols = next;
                }
                return Ok((linear, sols));
            }
        }
        if flags.manual
            && flags.check
            && flags.simplify == Some(false)
            && !flags.particular
            && !flags.implicit
            && let Some(solution) = affine_steps::solve(self, exprs, symbols)
        {
            // Keep the manual route's output shape. The exact substitution
            // steps have already verified these equations on the generic
            // domain, so don't expand their fully composed residuals.
            return Ok((false, vec![solution]));
        }
        let mut polys: Vec<Expr> = vec![];
        let mut ext: Vec<bela_polytools::poly::Poly> = vec![];
        let mut dens: Vec<Expr> = vec![];
        let mut failed: Vec<Expr> = vec![];
        let mut result: Vec<Sol> = vec![];
        let mut linear = true;
        // Whether some of the unknowns may be left free.
        let mut infinite = false;
        // Solutions that exist but can't be written down.
        let mut unwritten: Option<Error> = None;
        let check = flags.check;
        let mut check_exprs = Vec::with_capacity(exprs.len());
        for g in exprs {
            let row_dens = self.simple_dens(g, symbols);
            let compact = if check
                && !flags.manual
                && exprs.len() == symbols.len()
                && symbols.len() >= 3
                && !row_dens.is_empty()
                && matches!(g.node(), Node::Add(terms) if terms.len() <= 8)
                && !crate::util::has_where(g, |e| match e.node() {
                    Node::Number(n) => !n.is_exact(),
                    Node::Symbol(_) => !crate::assume::commutes(e),
                    Node::Add(_) | Node::Mul(_) => false,
                    Node::Pow([_, exp]) => {
                        !matches!(exp.as_number(), Some(crate::number::Number::Integer(_)))
                    }
                    _ => true,
                })
                && crate::order::node_count(g) < 256.0
                && let Ok(combined) = self.together(g)
            {
                // Keep the original poles. Combining the fractions before
                // inversion keeps a repeated denominator out of the
                // polynomial rows and, later, out of substituted residuals.
                if matches!(combined.node(), Node::Mul(_))
                    && crate::order::node_count(&combined) < crate::order::node_count(g)
                {
                    combined
                } else {
                    g.clone()
                }
            } else {
                g.clone()
            };
            for d in row_dens {
                if !dens.contains(&d) {
                    dens.push(d);
                }
            }
            check_exprs.push(compact.clone());
            let (i, d) = self.solve_invert(&compact, symbols)?;
            // An inverse may leave the finite polynomial coefficient domain:
            // exp(u)=0 formally produces log(0)=-oo. Do not feed that newly
            // introduced infinity to the linear solver's numeric field.
            // Keep the original equation for the nonlinear solver, which can
            // establish that the exponential has no finite zero. Original
            // nonfinite inputs still follow their normal validation path.
            let nonfinite = |e: &Expr| {
                crate::traverse::post_order(std::slice::from_ref(e))
                    .iter()
                    .any(|e| {
                        matches!(
                            e.node(),
                            Node::Special(
                                Special::Infinity
                                    | Special::NegativeInfinity
                                    | Special::ComplexInfinity
                                    | Special::NaN
                            )
                        )
                    })
            };
            if !i.is_zero() && nonfinite(&i) && !nonfinite(g) {
                failed.push(g.clone());
                continue;
            }
            if symbols.contains(&d) && linear {
                linear = self
                    .solve_linear(g, &self.zero(), std::slice::from_ref(&d), &[])?
                    .0
                    == d;
            }
            let g = self.sub(&d, &i)?;
            let g = self.as_numer_denom(&g).0;
            if flags.manual {
                failed.push(g);
                continue;
            }
            match self.extension_poly(&g, symbols)? {
                Some(p) => {
                    polys.push(g);
                    ext.push(p);
                }
                None => failed.push(g),
            }
        }
        if !polys.is_empty() {
            if polys.iter().all(|p| self.is_linear_in(p, symbols)) {
                let m = symbols.len();
                let mut rows = vec![];
                for p in &polys {
                    let mut row = vec![self.zero(); m + 1];
                    let pl = self.poly_new(p, symbols, None)?;
                    for (monom, coeff) in self.poly_terms(&pl) {
                        match monom.iter().position(|&e| e == 1) {
                            Some(j) => {
                                *row.get_mut(j).ok_or_else(|| {
                                    Error::Index(format!("Index out of range: a[{j}]"))
                                })? = coeff;
                            }
                            None => row[m] = self.neg(&coeff)?,
                        }
                    }
                    rows.push(row);
                }
                let r = if flags.particular {
                    flags.particular = false;
                    self.minsolve_linear_system(&rows, symbols, flags.quick.unwrap_or(false))?
                } else {
                    self.solve_linear_system(&rows, symbols)?
                };
                result = match r {
                    Some(r) if !r.is_empty() => vec![r],
                    Some(_) => vec![],
                    // What these equations exclude, others can't bring back.
                    None => return Ok((failed.is_empty(), vec![])),
                };
            } else {
                linear = false;
                if symbols.len() > polys.len() {
                    infinite = failed.is_empty();
                    let mut free: Vec<Expr> = vec![];
                    for p in &polys {
                        for s in self.free_symbols(p) {
                            if symbols.contains(&s) && !free.contains(&s) {
                                free.push(s);
                            }
                        }
                    }
                    crate::order::ordered(&mut free);
                    let mut got_s: Vec<Expr> = vec![];
                    result = vec![];
                    for syms in subsets(&free, free.len().min(polys.len())) {
                        match self.solve_poly_system_of_polys(&ext, &syms) {
                            Ok(Some(res)) => {
                                let mut seen: Vec<Vec<Expr>> = vec![];
                                for r in res {
                                    if seen.contains(&r) {
                                        continue;
                                    }
                                    seen.push(r.clone());
                                    let skip = r.iter().any(|r1| {
                                        let fs = self.free_symbols(r1);
                                        got_s.iter().any(|ss| fs.contains(ss))
                                    });
                                    if !skip {
                                        for s in &syms {
                                            if !got_s.contains(s) {
                                                got_s.push(s.clone());
                                            }
                                        }
                                        result.push(syms.iter().cloned().zip(r).collect());
                                    }
                                }
                            }
                            Ok(None) => {}
                            Err(e) if crate::polysys::algebraic::is_inexpressible(&e) => {
                                unwritten = Some(e);
                            }
                            Err(Error::NotImplemented(_)) => {}
                            Err(e) => return Err(e),
                        }
                    }
                    if got_s.is_empty() {
                        failed.extend(polys.iter().cloned());
                    }
                } else {
                    match self.solve_poly_system_of_polys(&ext, symbols) {
                        Ok(Some(res)) => {
                            let mut seen: Vec<Vec<Expr>> = vec![];
                            for r in res {
                                if !seen.contains(&r) {
                                    seen.push(r.clone());
                                    result.push(symbols.iter().cloned().zip(r).collect());
                                }
                            }
                        }
                        Ok(None) => return Ok((false, vec![])),
                        Err(e) if crate::polysys::algebraic::is_inexpressible(&e) => {
                            return Err(e);
                        }
                        Err(Error::NotImplemented(_)) => {
                            infinite = failed.is_empty();
                            failed.extend(polys.iter().cloned());
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        if result.is_empty() {
            result = vec![vec![]];
        }
        if !failed.is_empty() {
            linear = false;
            result = self.solve_failed(&failed, symbols, result, &flags, check)?;
        }
        if infinite && !flags.particular && !flags.implicit {
            let parts = components::split(self, &polys, symbols)?;
            if parts.len() > 1 {
                let mut flags = flags.clone();
                flags.split = true;
                result.retain(|r| !r.is_empty());
                let mut added: Vec<Sol> = vec![];
                for part in parts {
                    for solution in self.solve_system(&part, symbols, &flags)?.1 {
                        let mut known = false;
                        for r in result.iter().chain(&added) {
                            known = known || components::covers(self, r, &solution)?;
                        }
                        if known {
                            continue;
                        }
                        let mut kept = vec![];
                        for r in added {
                            if !components::covers(self, &solution, &r)? {
                                kept.push(r);
                            }
                        }
                        kept.push(solution);
                        added = kept;
                    }
                }
                result.extend(added);
            }
        }
        if result.is_empty() {
            return unwritten.map_or(Ok((false, vec![])), Err);
        }
        let default_simplify = !failed.is_empty();
        if flags.simplify_or(default_simplify) {
            for r in result.iter_mut() {
                for (_, v) in r.iter_mut() {
                    *v = self.simplified(v)?;
                }
            }
            flags.simplify = Some(false);
        }
        let opts = flags.check_opts();
        if flags.check {
            let mut keep = vec![];
            for mut r in result {
                let mut bad = false;
                for d in &dens {
                    if self.check_candidate(d, &mut r, opts, false, &mut None)? == Some(true) {
                        bad = true;
                        break;
                    }
                }
                if !bad {
                    keep.push(r);
                }
            }
            result = keep;
        }
        // An equation that was inverted holds only on one side of the inverse:
        // `sqrt(x + y) = -2` isn't `x + y = 4`, though that one is linear.
        let inverted = |e: &Expr| {
            crate::util::has_where(e, |n| {
                let arithmetic = match n.node() {
                    Node::Number(_) | Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
                    Node::Pow([_, exponent]) => {
                        matches!(
                            exponent.as_number(),
                            Some(crate::number::Number::Integer(_))
                        )
                    }
                    _ => false,
                };
                !arithmetic && !symbols.contains(n) && symbols.iter().any(|s| has(n, s))
            })
        };
        if check && (!linear || check_exprs.iter().any(inverted)) {
            let mut keep = vec![];
            // Without failed equations the values solve the polynomials
            // exactly. An equation that is one of them, or a quotient whose
            // denominator was checked above, holds, whatever the value of
            // nested radicals next to a branch cut suggests.
            let mut rational: Option<Vec<bool>> = None;
            for mut r in result {
                let mut bad = false;
                let exact = failed.is_empty();
                let algebraic = r
                    .iter()
                    .any(|(_, v)| crate::util::has_where(v, |e| self.is_rootof(e)));
                if exact && rational.is_none() {
                    rational = Some(
                        check_exprs
                            .iter()
                            .map(|e| {
                                let numerator = self.as_numer_denom(e).0;
                                symbols.iter().all(|s| self.is_polynomial_in(&numerator, s))
                            })
                            .collect(),
                    );
                }
                for (i, e) in check_exprs.iter().enumerate() {
                    let holds = exact && rational.as_ref().is_some_and(|r| r[i]);
                    if holds && algebraic {
                        continue;
                    }
                    let zero = self.check_candidate(e, &mut r, opts, !flags.implicit, &mut None)?;
                    if !holds && !self.holds_with(e, &r, zero, symbols)? {
                        bad = true;
                        break;
                    }
                }
                if !bad {
                    keep.push(r);
                }
            }
            result = keep;
        }
        result.retain(|r| !r.is_empty());
        Ok((linear, result))
    }
    fn solve_failed(
        &self,
        failed: &[Expr],
        symbols: &[Expr],
        mut result: Vec<Sol>,
        flags: &SolveFlags,
        check: bool,
    ) -> Result<Vec<Sol>> {
        let legal: Vec<Expr> = symbols.to_vec();
        let ok_syms = |e: &Expr, sort: bool| -> Result<Vec<Expr>> {
            let fs = self.free_symbols(e);
            let mut rv: Vec<Expr> = legal.iter().filter(|s| fs.contains(s)).cloned().collect();
            if sort {
                let mut keyed = vec![];
                for s in rv {
                    let key = match self.poly_new(e, std::slice::from_ref(&s), None) {
                        Ok(ep) => {
                            let lc = self.poly_lc(&ep);
                            let cs = self.free_symbols(&lc);
                            let inrv = cs
                                .iter()
                                .filter(|c| fs.contains(c) && legal.contains(c))
                                .count();
                            (
                                self.poly_degree(&ep, 0).unwrap_or(-1) as f64,
                                inrv as f64,
                                cs.len() as f64,
                            )
                        }
                        Err(_) => (f64::INFINITY, f64::INFINITY, f64::INFINITY),
                    };
                    keyed.push((key, crate::order::sort_key(&s), s));
                }
                keyed.sort_by(|a, b| {
                    a.0.partial_cmp(&b.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| a.1.cmp(&b.1))
                });
                rv = keyed.into_iter().map(|(_, _, s)| s).collect();
            }
            Ok(rv)
        };
        let mut eqs = failed.to_vec();
        let mut lens = vec![];
        for e in &eqs {
            lens.push(ok_syms(e, false)?.len());
        }
        let mut idx: Vec<usize> = (0..eqs.len()).collect();
        let keys: Vec<_> = eqs.iter().map(crate::order::sort_key).collect();
        idx.sort_by(|&a, &b| {
            lens[a]
                .cmp(&lens[b])
                .then_with(|| {
                    crate::order::node_count(&eqs[a])
                        .partial_cmp(&crate::order::node_count(&eqs[b]))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| keys[a].cmp(&keys[b]))
        });
        eqs = idx.into_iter().map(|i| eqs[i].clone()).collect();
        let u = self.dummy(None, &[], None)?;
        for eq in &eqs {
            let mut newresult: Vec<Sol> = vec![];
            let mut bad_results: Vec<Sol> = vec![];
            let mut hit = false;
            for r in &result {
                let mut got_s: Vec<Expr> = vec![];
                let eq2 = self.subs_dict(eq, r)?;
                // The preliminary minimal check tries to decide a constant
                // residual before solving for another unknown. An exposed
                // unit-coefficient unknown that occurs nowhere else cannot
                // cancel, so expanding the rest of this equation is wasted.
                let exposed_unknown = check
                    && !r.is_empty()
                    && match eq2.node() {
                        Node::Add(terms) => terms.iter().enumerate().any(|(i, term)| {
                            let symbol = match term.node() {
                                Node::Symbol(_) => term,
                                Node::Mul(args) if args.len() == 2 && args[0] == self.int(-1) => {
                                    &args[1]
                                }
                                _ => return false,
                            };
                            matches!(symbol.node(), Node::Symbol(s) if s.given().is_empty()
                            && s.custom_assumptions().is_empty() && s.subclass().is_none())
                                && legal.contains(symbol)
                                && terms
                                    .iter()
                                    .enumerate()
                                    .all(|(j, t)| j == i || !crate::util::has(t, symbol))
                        }),
                        _ => false,
                    };
                if check
                    && !r.is_empty()
                    && (!exposed_unknown
                        || crate::util::has_where(&eq2, crate::checksol::is_illegal))
                {
                    let opts = CheckOpts {
                        minimal: true,
                        ..CheckOpts::default()
                    };
                    let b = self.checksol(&u, &[(u.clone(), eq2.clone())], opts)?;
                    if let Some(b) = b {
                        if b {
                            newresult.push(r.clone());
                        } else {
                            bad_results.push(r.clone());
                        }
                        continue;
                    }
                }
                let oks = ok_syms(&eq2, true)?;
                if oks.is_empty() {
                    // Nothing is left to solve for. Whether the equation
                    // holds is decided with the finished solutions.
                    newresult.push(r.clone());
                    continue;
                }
                for s in &oks {
                    let soln = match self.vsolve_f(&eq2, s, flags) {
                        Ok(v) => v,
                        Err(Error::NotImplemented(_)) => continue,
                        Err(e) => return Err(e),
                    };
                    for sol in soln {
                        let fs = self.free_symbols(&sol);
                        if got_s.iter().any(|ss| fs.contains(ss)) {
                            continue;
                        }
                        let mut rnew = r.clone();
                        for (_, v) in rnew.iter_mut() {
                            *v = self.subs(v, s, &sol)?;
                        }
                        rnew.push((s.clone(), sol.clone()));
                        let mut superset = false;
                        for i in &newresult {
                            if i.len() < rnew.len() {
                                let mut sub = true;
                                for (k, v) in i {
                                    let vv = self.xreplace_pairs_pub(v, &rnew);
                                    if !rnew.iter().any(|(a, b)| a == k && *b == vv) {
                                        sub = false;
                                        break;
                                    }
                                }
                                if sub {
                                    superset = true;
                                    break;
                                }
                            }
                        }
                        if !superset {
                            newresult.push(rnew);
                        }
                    }
                    hit = true;
                    got_s.push(s.clone());
                }
                if !hit {
                    return Err(Error::NotImplemented(format!(
                        "could not solve {}",
                        crate::display::to_str(&eq2)
                    )));
                }
            }
            result = newresult;
            for b in bad_results {
                result.retain(|r| *r != b);
            }
        }
        Ok(result)
    }
    fn holds_with(
        &self,
        equation: &Expr,
        solution: &Sol,
        zero: Option<bool>,
        symbols: &[Expr],
    ) -> Result<bool> {
        if zero == Some(true) {
            return Ok(true);
        }
        let residual = self.subs_dict(equation, solution)?;
        if zero == Some(false) {
            let on_region = !self.free_symbols(&residual).is_empty()
                && symbols.iter().any(|s| single::has_branches(equation, s))
                && validation::vanishes_on_region(self, &residual)?;
            return if on_region {
                Err(validation::holds_on_region())
            } else {
                Ok(false)
            };
        }
        let free = self.free_symbols(&residual);
        // An unknown without a value of its own is a parameter of the solution.
        let verdict = if solution.iter().any(|(s, _)| free.contains(s)) {
            None
        } else {
            single::verdict_by_values(self, &residual)?
        };
        // As for one equation, a solution for some values of the parameters
        // stays, and one for none of those that were tried does not.
        verdict.ok_or_else(|| single::not_impl(equation))
    }
    fn extension_poly(
        &self,
        g: &Expr,
        symbols: &[Expr],
    ) -> Result<Option<bela_polytools::poly::Poly>> {
        let opts = bela_polytools::options::PolyOpts {
            gens: symbols.to_vec(),
            extension: true,
            ..Default::default()
        };
        match self.poly_new_opts(g, &opts) {
            Ok(p) => Ok(Some(p)),
            Err(Error::Polynomial(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn solve_poly_system_of_polys(
        &self,
        polys: &[bela_polytools::poly::Poly],
        gens: &[Expr],
    ) -> Result<Option<crate::polysys::Solutions>> {
        let opts = bela_polytools::options::PolyOpts {
            gens: gens.to_vec(),
            ..Default::default()
        };
        if let [f, g] = polys {
            // `Poly._from_poly(rep, opt)`: reordered to `gens`, or rebuilt
            // from its expression when the generators differ as sets.
            let from_poly = |p: &bela_polytools::poly::Poly| -> Result<bela_polytools::poly::Poly> {
                if p.gens.as_slice() == gens {
                    return Ok(p.clone());
                }
                let perm: Option<Vec<usize>> = gens
                    .iter()
                    .map(|x| p.gens.iter().position(|y| y == x))
                    .collect();
                match perm {
                    Some(perm) if p.gens.len() == gens.len() => Ok(self.poly_reorder(p, &perm)),
                    _ => self.poly_new_opts(&self.poly_as_expr(p), &opts),
                }
            };
            let (f, g) = self.poly_unify(&from_poly(f)?, &from_poly(g)?)?;
            return self.solve_poly_system_polys(&[f, g], false);
        }
        let es: Vec<Expr> = polys.iter().map(|p| self.poly_as_expr(p)).collect();
        let is_poly = vec![true; es.len()];
        match self.parallel_poly_from_expr_mixed(&es, &is_poly, &opts)? {
            Ok(ps) => self.solve_poly_system_polys(&ps, false),
            Err(_) => Err(Error::Polynomial(format!(
                "ComputationFailed: solve_poly_system({}) failed without generators",
                es.len()
            ))),
        }
    }
    fn is_linear_in(&self, g: &Expr, symbols: &[Expr]) -> bool {
        match self.poly_new(g, symbols, None) {
            Ok(p) => self
                .poly_terms(&p)
                .iter()
                .all(|(m, _)| m.iter().sum::<usize>() <= 1),
            Err(_) => false,
        }
    }
}
