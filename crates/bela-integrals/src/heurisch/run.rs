//! The body of `heurisch`: the terms, their variables and derivation, the
//! retries with the other mappings and with `rewrite=True`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/heurisch.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::hash::ExprMap;
use crate::order::ordered;
use crate::rewrite::Target;
use crate::traverse::has_float;

use super::ansatz::Setup;
use super::{DiffCache, HeurischOpts, Mappings};

/// The classes `heurisch` gives up on.
const UNSUPPORTED: [Func; 9] = [
    Func::Abs,
    Func::Re,
    Func::Im,
    Func::Sign,
    Func::Heaviside,
    Func::DiracDelta,
    Func::Floor,
    Func::Ceiling,
    Func::Arg,
];

const TRIG: [Func; 3] = [Func::Sin, Func::Cos, Func::Cot];
const HYPER: [Func; 3] = [Func::Sinh, Func::Cosh, Func::Coth];

fn has_funcs(e: &Expr, fs: &[Func]) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if fs.contains(f)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischRunContextInternal {
    fn heurisch_impl(
        &self,
        f: &Expr,
        x: &Expr,
        opts: &HeurischOpts,
        symbol_index: i64,
        mappings: Option<&mut Mappings>,
        unnecessary_permutations: Vec<(Expr, Expr)>,
    ) -> Result<Option<Expr>>;
    /// The integrand and derivative generators in structural order.
    fn heurisch_terms_ordered(
        &self,
        f: &Expr,
        x: &Expr,
        hints: &Option<Vec<Expr>>,
        dcache: &mut DiffCache,
    ) -> Result<Vec<Expr>>;
}

impl HeurischRunContextInternal for crate::Context {
    fn heurisch_impl(
        &self,
        f: &Expr,
        x: &Expr,
        opts: &HeurischOpts,
        symbol_index: i64,
        mappings: Option<&mut Mappings>,
        unnecessary_permutations: Vec<(Expr, Expr)>,
    ) -> Result<Option<Expr>> {
        use bela_polytools::coefficient_domain::needs_coefficient_validation;
        use bela_polytools::coefficient_domain::validate_coefficient_algorithm;
        if needs_coefficient_validation(f) {
            let mut validation_mappings = mappings.as_ref().map(|m| (**m).clone());
            let mut unsupported = false;
            validate_coefficient_algorithm(|| {
                unsupported = self
                    .heurisch_impl(
                        f,
                        x,
                        opts,
                        symbol_index,
                        validation_mappings.as_mut(),
                        unnecessary_permutations.clone(),
                    )?
                    .is_none();
                Ok::<_, crate::Error>(())
            })?;
            // Declining an ansatz is not an antiderivative certificate. Keep
            // this real legacy validation outcome so later methods run; never
            // accept a computed expression from the formal diagnostic pass.
            if unsupported {
                return Ok(None);
            }
        }
        // There are some functions that Heurisch cannot currently handle,
        // so do not even try.
        if !opts.try_heurisch && has_funcs(f, &UNSUPPORTED) {
            return Ok(None);
        }
        if !self.mfree(f, x) {
            return Ok(Some(self.mul_(vec![f.clone(), x.clone()])));
        }
        let (indep, mut f) = match f.node() {
            Node::Add(_) => (self.one(), f.clone()),
            _ => self.as_independent(f, std::slice::from_ref(x), None),
        };
        let mut rewrite = opts.rewrite;
        if rewrite {
            f = self.rewrite_only(&f, &TRIG, Target::Tan)?;
            f = self.rewrite_only(&f, &HYPER, Target::Tanh)?;
        } else if !has_funcs(&f, &TRIG) && !has_funcs(&f, &HYPER) {
            rewrite = true;
        }
        let mut dcache = DiffCache {
            x: x.clone(),
            cache: ExprMap::default(),
        };
        let inexact = std::iter::once(&f)
            .chain(opts.hints.iter().flatten())
            .any(has_float);
        let reference_order = if inexact {
            self.heurisch_terms_set_order(&f, x, &opts.hints, &mut dcache)?
        } else {
            None
        };
        let terms = match reference_order {
            Some(terms) => terms,
            None => self.heurisch_terms_ordered(&f, x, &opts.hints, &mut dcache)?,
        };
        let vs = self.heurisch_symbols("x", terms.len(), symbol_index)?;
        // sort mapping expressions from largest to smallest (last is always x).
        let mut keyed: Vec<Expr> = terms
            .iter()
            .zip(&vs)
            .map(|(t, v)| {
                let (_, dep) = self.as_independent(t, std::slice::from_ref(x), None);
                self.tuple_(vec![dep, self.tuple_(vec![t.clone(), v.clone()])])
            })
            .collect();
        ordered(&mut keyed);
        let mut mapping: Vec<(Expr, Expr)> = keyed
            .iter()
            .rev()
            .map(|k| (k.args()[1].args()[0].clone(), k.args()[1].args()[1].clone()))
            .collect();
        let rev_mapping: Vec<(Expr, Expr)> = mapping
            .iter()
            .map(|(k, v)| (v.clone(), k.clone()))
            .collect();
        let mut local;
        let (mappings, unnecessary): (&mut Mappings, Vec<(Expr, Expr)>) = match mappings {
            None => {
                // `x` is always a term, but an interrupted walk finds none.
                let Some(last) = mapping.pop() else {
                    return Ok(None);
                };
                // permute types of objects
                let mut groups: Vec<(String, Vec<(Expr, Expr)>)> = vec![];
                for p in &mapping {
                    let ty = crate::order::class_name(&p.0).to_string();
                    match groups.iter_mut().find(|(t, _)| *t == ty) {
                        Some(g) => g.1.push(p.clone()),
                        None => groups.push((ty, vec![p.clone()])),
                    }
                }
                local = Mappings::new(groups.into_iter().map(|(_, g)| g).collect());
                (&mut local, vec![last])
            }
            Some(m) => (m, unnecessary_permutations),
        };
        let mut found = None;
        while let Some(m) = mappings.next_mapping() {
            let mut m = m;
            m.extend(unnecessary.iter().cloned());
            let sub = |e: &Expr| self.msubs_seq(e, &m);
            let mut diffs = vec![];
            for g in &terms {
                diffs.push(sub(&self.heurisch_diff(&mut dcache, g)?)?);
            }
            // A finite caller expression can acquire an undefined derivative
            // in an internal parameter specialization (e.g. a cancelled 0/0).
            // Such a mapping is not a differential-field ansatz. Decline it
            // before polynomial division; retain caller-nonfinite validation.
            if !needs_coefficient_validation(&f) && diffs.iter().any(needs_coefficient_validation) {
                continue;
            }
            let denoms: Vec<Expr> = diffs.iter().map(|g| self.as_numer_denom(g).1).collect();
            if denoms.iter().all(|h| self.mis_poly(h, &vs)) && self.mis_ratfn(&sub(&f)?, &vs) {
                let mut denom = denoms[0].clone();
                for q in &denoms[1..] {
                    denom = self.validation_lcm(&denom, q, &vs)?;
                }
                found = Some((m, diffs, denom));
                break;
            }
        }
        let Some((m, diffs, denom)) = found else {
            if !rewrite {
                let o = HeurischOpts {
                    rewrite: true,
                    hints: opts.hints.clone(),
                    ..Default::default()
                };
                if let Some(r) =
                    self.heurisch_impl(&f, x, &o, symbol_index, None, unnecessary.clone())?
                {
                    return Ok(Some(self.mul_(vec![indep, r])));
                }
            }
            return Ok(None);
        };
        let setup = Setup {
            symbol_index,
            vs: vs.clone(),
            terms: terms.clone(),
            mapping: m,
            numers: diffs
                .iter()
                .map(|g| self.mcancel(&self.mul_(vec![denom.clone(), g.clone()])))
                .collect::<Result<_>>()?,
            denom,
        };
        let problem = setup.problem(self, &f, opts.degree_offset)?;
        let solution = if mappings.unsolved.contains(&problem) {
            None
        } else {
            self.heurisch_solve(&setup, &f, opts.degree_offset)?
        };
        match solution {
            Some(solution) => {
                let antideriv = self.subs_dict(&solution, &rev_mapping)?;
                let mut antideriv = self.expand(&self.mcancel(&antideriv)?)?;
                if let Node::Add(_) = antideriv.node() {
                    antideriv = self
                        .as_independent(&antideriv, std::slice::from_ref(x), None)
                        .1;
                }
                Ok(Some(self.mul_(vec![indep, antideriv])))
            }
            None => {
                mappings.unsolved.push(problem);
                if opts.retries >= 0 {
                    let o = HeurischOpts {
                        rewrite,
                        hints: opts.hints.clone(),
                        retries: opts.retries - 1,
                        ..Default::default()
                    };
                    if let Some(r) =
                        self.heurisch_impl(&f, x, &o, symbol_index, Some(mappings), unnecessary)?
                    {
                        return Ok(Some(self.mul_(vec![indep, r])));
                    }
                }
                Ok(None)
            }
        }
    }
    fn heurisch_terms_ordered(
        &self,
        f: &Expr,
        x: &Expr,
        hints: &Option<Vec<Expr>>,
        dcache: &mut DiffCache,
    ) -> Result<Vec<Expr>> {
        let mut terms = self.heurisch_components(f, x)?;
        if hints.as_ref().is_some_and(Vec::is_empty) {
            ordered(&mut terms);
        }
        match hints {
            Some(h) if h.is_empty() => self.heurisch_hints(&mut terms, x, dcache)?,
            Some(h) => {
                for g in h {
                    if !terms.contains(g) {
                        terms.push(g.clone());
                    }
                }
            }
            None => {}
        }
        // The derivative cache can fill in related generators (e.g. Bessel
        // functions), so order the input as well as the final generator list.
        ordered(&mut terms);
        for g in terms.clone() {
            let d = self.heurisch_diff(dcache, &g)?;
            for c in self.heurisch_components(&d, x)? {
                if !terms.contains(&c) {
                    terms.push(c);
                }
            }
        }
        ordered(&mut terms);
        Ok(terms)
    }
}
