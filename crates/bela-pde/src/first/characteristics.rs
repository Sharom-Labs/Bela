//! First integrals of the characteristic system `dv_i/ds = rates_i(v)`.

use bela_core::{Context, Expr, Node, Result};
use bela_ode::ode::util::*;

use super::combinations::combinations;
use super::pair::integral_of;
use crate::algebra::{isolate, rank, ratio};

/// `variables.len() - 1` independent functions that are constant along the
/// characteristics; `None` when they are not all found. `last` is a variable
/// that is integrated after the others where possible (the unknown function).
pub fn first_integrals(
    c: &Context,
    variables: &[Expr],
    rates: &[Expr],
    last: &Expr,
) -> Result<Option<Vec<Expr>>> {
    for radicals in [false, true] {
        let found = System::new(c, variables, rates, last).run(radicals)?;
        if found.len() + 1 == variables.len() && rank(c, &found, variables)? == found.len() {
            return Ok(Some(found));
        }
        // No variable is eliminated from two: the second round is the same.
        if rates.iter().filter(|r| !r.is_zero()).count() < 3 {
            break;
        }
    }
    Ok(None)
}

/// The system during elimination: some variables are expressed through
/// others and the integrals found.
struct System<'a> {
    c: &'a Context,
    last: &'a Expr,
    /// The variables left, with their rates in terms of them and `names`.
    active: Vec<(Expr, Expr)>,
    /// A symbol for each integral, and the integral in the variables.
    names: Vec<(Expr, Expr)>,
    found: Vec<Expr>,
}

impl<'a> System<'a> {
    fn new(c: &'a Context, variables: &'a [Expr], rates: &[Expr], last: &'a Expr) -> Self {
        let mut active = vec![];
        let mut found = vec![];
        for (v, r) in variables.iter().zip(rates) {
            if r.is_zero() {
                found.push(v.clone());
            } else {
                active.push((v.clone(), r.clone()));
            }
        }
        System {
            c,
            last,
            active,
            names: vec![],
            found,
        }
    }

    fn run(mut self, radicals: bool) -> Result<Vec<Expr>> {
        while self.active.len() > 1 {
            if self.pair_step(radicals)? {
                continue;
            }
            if self.combination_step(radicals)? {
                continue;
            }
            break;
        }
        Ok(self.found)
    }

    /// The rate of `b` per unit of `a`.
    fn slope(&self, a: usize, b: usize) -> Result<Expr> {
        ratio(self.c, &self.active[b].1, &self.active[a].1)
    }

    /// How much a pair is worse than an equation linear in `b`, or with a
    /// polynomial in `a` only: the same pair is there the other way round.
    fn detour(&self, slope: &Expr, a: usize, b: usize) -> Result<i64> {
        let (a, b) = (&self.active[a].0, &self.active[b].0);
        Ok(if has(slope, b) {
            if has(&diff(self.c, slope, b)?, b) {
                3
            } else {
                0
            }
        } else if has(&numer_denom(self.c, slope).1, a) {
            5
        } else {
            0
        })
    }

    fn depends(&self, e: &Expr, except: &[usize]) -> bool {
        (0..self.active.len()).any(|k| !except.contains(&k) && has(e, &self.active[k].0))
    }

    /// Solve one equation with two of the variables only, and eliminate one.
    fn pair_step(&mut self, radicals: bool) -> Result<bool> {
        let n = self.active.len();
        let mut pairs = vec![];
        for a in 0..n {
            for b in 0..n {
                if a == b || self.active[a].0 == *self.last {
                    continue;
                }
                let slope = self.slope(a, b)?;
                if self.depends(&slope, &[a, b]) {
                    continue;
                }
                let late = n > 2 && self.active[b].0 == *self.last;
                let cost = self.c.count_ops(&slope)
                    + self.detour(&slope, a, b)?
                    + if late { 1000 } else { 0 };
                pairs.push((cost, a, b, slope));
            }
        }
        pairs.sort_by_key(|(cost, a, b, _)| (*cost, *a, *b));
        let mut tried: Vec<(usize, usize)> = vec![];
        for (_, a, b, slope) in pairs {
            if tried.contains(&(b, a)) {
                continue;
            }
            tried.push((a, b));
            let constants: Vec<Expr> = self.names.iter().map(|(k, _)| k.clone()).collect();
            let (t, v) = (self.active[a].0.clone(), self.active[b].0.clone());
            let Some(integral) = integral_of(self.c, &slope, &t, &v, &constants)? else {
                continue;
            };
            if self.eliminate(&integral, &[b, a], radicals)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Take the variables, at `places` first, out of the system with an
    /// integral; `false` when none can be expressed.
    fn eliminate(&mut self, integral: &Expr, places: &[usize], radicals: bool) -> Result<bool> {
        let c = self.c;
        let name = dummy(c, "K");
        let whole = self.in_variables(integral)?;
        if self.active.len() == 2 {
            self.found.push(whole);
            self.active.pop();
            return Ok(true);
        }
        // A variable that the slopes of the others do not have goes first.
        let mut choice = None;
        for &gone in places {
            let v = self.active[gone].0.clone();
            let base = (0..self.active.len()).find(|&k| k != gone);
            let Some(base) = base else { continue };
            let mut rates = vec![];
            for k in (0..self.active.len()).filter(|&k| k != gone) {
                rates.push((self.active[k].0.clone(), self.slope(base, k)?));
            }
            if rates.iter().all(|(_, r)| !has(r, &v)) {
                choice = Some(rates);
                break;
            }
        }
        if choice.is_none() {
            for &gone in places {
                let v = self.active[gone].0.clone();
                let Some(inverse) = isolate(c, integral, &name, &v)? else {
                    continue;
                };
                if !radicals && has_radical(&inverse) {
                    continue;
                }
                let mut rates = vec![];
                for (k, (w, r)) in self.active.iter().enumerate() {
                    if k == gone {
                        continue;
                    }
                    let r = subs(c, r, &v, &inverse)?;
                    rates.push((w.clone(), ratio(c, &r, &c.one())?));
                }
                choice = Some(rates);
                break;
            }
        }
        let Some(rates) = choice else {
            return Ok(false);
        };
        if rates.iter().any(|(_, r)| has_infinity(r)) {
            return Ok(false);
        }
        self.names.push((name, whole.clone()));
        self.found.push(whole);
        // With the others expressed, a rate can be zero.
        self.active.clear();
        for (v, r) in rates {
            if r.is_zero() {
                self.found.push(v);
            } else {
                self.active.push((v, r));
            }
        }
        Ok(true)
    }

    fn combination_step(&mut self, radicals: bool) -> Result<bool> {
        let c = self.c;
        let symbols: Vec<Expr> = self.active.iter().map(|(v, _)| v.clone()).collect();
        let rates: Vec<Expr> = self.active.iter().map(|(_, r)| r.clone()).collect();
        let new = combinations(c, &symbols, &rates)?;
        if new.is_empty() {
            return Ok(false);
        }
        if new.len() + 1 == symbols.len() {
            for e in new {
                let e = self.in_variables(&e)?;
                self.found.push(e);
            }
            self.active.truncate(1);
            return Ok(true);
        }
        let places: Vec<usize> = (0..symbols.len()).rev().collect();
        for e in new {
            let places: Vec<usize> = places
                .iter()
                .copied()
                .filter(|&k| has(&e, &symbols[k]))
                .collect();
            if self.eliminate(&e, &places, radicals)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn in_variables(&self, e: &Expr) -> Result<Expr> {
        let e = self.c.subs_dict(e, &self.names)?;
        debug_assert!(self.names.iter().all(|(k, _)| !has(&e, k)));
        Ok(e)
    }
}

/// Whether `e` has a root of a sum.
fn has_radical(e: &Expr) -> bool {
    has_where(e, |n| match n.node() {
        Node::Pow([b, p]) => is_add(b) && is_rational_lit(p) && !is_integer_lit(p),
        _ => false,
    })
}
