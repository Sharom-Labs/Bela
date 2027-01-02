//! `_transolve`: transcendental equations, the exponential
//! (`_solve_exponential`) and logarithmic (`_solve_logarithm`) kinds,
//! with the classifiers `_is_exponential`, `_is_logarithmic` and
//! `_is_lambert`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::verify::{solutions_among, vanishes};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::set_node::is_finiteset;
use crate::util::{exp_arg, has, has_where, is_add, is_func, is_trig_or_hyp, term_factors};

fn power_base(c: &crate::Context, e: &Expr, exponent: &Expr) -> Option<Expr> {
    match e.node() {
        Node::Pow([b, power]) if power == exponent && !has(b, exponent) => Some(b.clone()),
        Node::Func(Func::Exp, args) if &args[0] == exponent => Some(c.special(Special::E)),
        _ => None,
    }
}

/// The two sides of a difference of powers with unit coefficients.
fn power_sides(c: &crate::Context, f: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    if let Some(base) = power_base(c, f, x) {
        return Some((base, c.zero()));
    }
    let Node::Add(terms) = f.node() else {
        return None;
    };
    let [p, q] = terms.as_ref() else { return None };
    for (left, right) in [(p, q), (q, p)] {
        for (sign, side) in [(c.one(), left.clone()), (c.int(-1), c.neg_(left))] {
            if let Some(base) = power_base(c, &side, x) {
                return Some((base, c.mul_(vec![c.neg_(&sign), right.clone()])));
            }
        }
    }
    None
}

fn lattice(c: &crate::Context, offset: &Expr, log: &Expr, domain: &Expr) -> Result<Expr> {
    let n = c.dummy(Some("n"), &[], None)?;
    let step = c.div(
        &c.mul([c.int(2), c.pi(), c.imaginary_unit(), n.clone()])?,
        log,
    )?;
    let body = c.add([offset.clone(), step])?;
    let periods = c.imageset(
        &c.lambda1(&n, &body)?,
        vec![c.set_singleton(Compound::Integers)],
    )?;
    if c.is_complexes(domain) {
        Ok(periods)
    } else {
        c.intersect2(&periods, domain)
    }
}

/// On finite complex arguments exp(u) and exp(v) agree exactly when
/// u - v belongs to 2*pi*i*Integers. Solve the affine difference there,
/// without taking separate principal logarithms of the two sides.
fn affine_exponential_fibers(
    c: &crate::Context,
    f: &Expr,
    x: &Expr,
    domain: &Expr,
) -> Result<Option<Expr>> {
    let Node::Add(terms) = f.node() else {
        return Ok(None);
    };
    let [l, r] = terms.as_ref() else {
        return Ok(None);
    };
    let (l, r) = if exp_arg(l).is_some() { (l, r) } else { (r, l) };
    let Some(u) = exp_arg(l) else {
        return Ok(None);
    };
    let Node::Mul(factors) = r.node() else {
        return Ok(None);
    };
    let [first, second] = factors.as_ref() else {
        return Ok(None);
    };
    let minus = c.int(-1);
    let negative = if *first == minus {
        second
    } else if *second == minus {
        first
    } else {
        return Ok(None);
    };
    let Some(v) = exp_arg(negative) else {
        return Ok(None);
    };
    if !c.is_complexes(domain) {
        return Ok(None);
    }
    let (Some(first), Some(second)) = (
        c.linear_coeffs(&u, std::slice::from_ref(x)),
        c.linear_coeffs(&v, std::slice::from_ref(x)),
    ) else {
        return Ok(None);
    };
    let [a, b] = first.as_slice() else {
        return Ok(None);
    };
    let [d, e] = second.as_slice() else {
        return Ok(None);
    };
    let m = c.sub(a, d)?;
    let k = c.sub(b, e)?;
    let zero = c.zero();

    let finite = c.and_or(
        true,
        [a, b, d, e]
            .into_iter()
            // A symbol without assumptions stands for a complex number.
            .filter(|coefficient| {
                coefficient.has_extended_symbol()
                    || crate::assume::ask(coefficient, crate::assume::Fact::Finite) == Some(false)
            })
            .map(|coefficient| c.contains_new(coefficient, domain, true))
            .collect::<Result<Vec<_>>>()?,
    )?;
    let equal = c.relational(Compound::Equality, &m, &zero)?;
    let guard = |condition: &Expr, region: &Expr| c.condition_set(x, condition, region);
    let mut answers = vec![];
    let regular = c.and_or(true, vec![finite.clone(), c.not(&equal)?])?;
    if !crate::set_node::is_false(&regular) {
        let offset = c.div(&c.neg(&k)?, &m)?;
        answers.push(guard(&regular, &lattice(c, &offset, &m, domain)?)?);
    }
    if !crate::set_node::is_false(&equal) {
        let periods = lattice(c, &zero, &c.one(), domain)?;
        let constant_equal = c.set_contains(&periods, &k)?;
        answers.push(guard(
            &c.and_or(true, vec![finite.clone(), equal, constant_equal])?,
            domain,
        )?);
    }
    if !crate::set_node::is_true(&finite) {
        let equation = c.relational(Compound::Equality, f, &zero)?;
        answers.push(guard(
            &c.and_or(true, vec![c.not(&finite)?, equation])?,
            domain,
        )?);
    }
    c.set_union(answers, true).map(Some)
}

/// Solve the repeated-exponent and unit-target cases before inversion can
/// erase the divisor `log(base)` (as in `log(1)/log(base)`).
pub(super) fn solve_power_fibers(
    c: &crate::Context,
    f: &Expr,
    x: &Expr,
    domain: &Expr,
) -> Result<Option<Expr>> {
    use crate::assume::{Fact, ask};
    let difference;
    let f = if let Node::Compound(Compound::Equality, sides) = f.node() {
        difference = c.sub(&sides[0], &sides[1])?;
        &difference
    } else {
        f
    };
    if let Some(solution) = affine_exponential_fibers(c, f, x, domain)? {
        return Ok(Some(solution));
    }
    let Some((base, rhs)) = power_sides(c, f, x) else {
        return Ok(None);
    };
    if c.set_is_subset(domain, &c.complexes())? != Some(true) {
        return Ok(None);
    }
    let zero = c.zero();
    let one = c.one();
    let eq = |a: &Expr, b: &Expr| c.relational(Compound::Equality, a, b);
    let ne = |a: &Expr, b: &Expr| c.relational(Compound::Unequality, a, b);
    let and = |parts| c.and_or(true, parts);
    let guard = |test: &Expr, set: &Expr| {
        if let Node::Symbol(symbol) = x.node()
            && !symbol.given().is_empty()
            && crate::set_node::is_false(&c.set_contains(set, x)?)
        {
            // Solveset ignores the old assumptions on its bound variable.
            let bound = c.dummy(Some(symbol.name()), &[], None)?;
            return c.condition_set(&bound, &c.xreplace1(test, x, &bound), set);
        }
        c.condition_set(x, test, set)
    };
    let point = |value: Expr| c.intersect2(&c.finite_set(vec![value], true)?, domain);
    let finite = |e: &Expr| c.contains_new(e, &c.complexes(), true);
    let log = |e: &Expr| c.func(Func::Log, std::slice::from_ref(e));
    let abs = |e: &Expr| c.func(Func::Abs, std::slice::from_ref(e));
    let is_true = crate::set_node::is_true;
    let is_false = crate::set_node::is_false;
    let real = c.is_real_domain(domain)?;
    let mut pieces = vec![];
    if let Some(other) = power_base(c, &rhs, x) {
        // At x=0 both powers are 1, including the zero-base convention.
        // For nonzero finite bases compare the principal logarithms, not
        // log(base/other): the latter need not be their difference.
        let same = eq(&base, &other)?;
        let nonzero = and(vec![
            finite(&base)?,
            finite(&other)?,
            ne(&base, &zero)?,
            ne(&other, &zero)?,
        ])?;
        let equal = and(vec![same.clone(), nonzero.clone()])?;
        pieces.push(guard(&equal, domain)?);
        let different = and(vec![nonzero.clone(), c.not(&same)?])?;
        if !is_false(&different) {
            let magnitude_differs = ne(&abs(&base)?, &abs(&other)?)?;
            if !real || !is_true(&magnitude_differs) {
                let log_ratio = if ask(&base, Fact::Positive) == Some(true)
                    && ask(&other, Fact::Positive) == Some(true)
                {
                    log(&c.div(&base, &other)?)?
                } else {
                    c.sub(&log(&base)?, &log(&other)?)?
                };
                let conditions = if real {
                    and(vec![different, c.not(&magnitude_differs)?])?
                } else {
                    different
                };
                if !is_false(&conditions) {
                    pieces.push(guard(&conditions, &lattice(c, &zero, &log_ratio, domain)?)?);
                }
            }
        }
        let exceptional = and(vec![
            c.not(&nonzero)?,
            c.and_or(
                false,
                vec![same, c.not(&finite(&base)?)?, c.not(&finite(&other)?)?],
            )?,
        ])?;
        if !is_false(&exceptional) {
            // Only the zero/zero and possibly non-finite fibers remain.
            // Their definedness depends on the original powers.
            pieces.push(guard(&and(vec![exceptional, eq(f, &zero)?])?, domain)?);
        }
        pieces.push(point(zero)?);
    } else if real && rhs.is_zero() && base.is_zero() {
        let positive_reals = c.interval(&zero, &c.oo(), true, true)?;
        return c.intersect2(domain, &positive_reals).map(Some);
    } else if real && !has(&base, x) && !has(&rhs, x) {
        let exponent = match rhs.node() {
            _ if rhs.is_one() => Some(zero.clone()),
            _ if rhs == base => Some(one.clone()),
            Node::Pow([b, e]) if *b == base && ask(e, Fact::Real) == Some(true) => Some(e.clone()),
            _ => None,
        };
        let positive = ask(&base, Fact::Positive) == Some(true);
        if exponent.is_none() {
            if !positive
                || ask(&rhs, Fact::Positive) != Some(true)
                || ask(&c.sub(&rhs, &one)?, Fact::Zero) != Some(false)
                || ask(&c.sub(&base, &one)?, Fact::Zero) == Some(false)
            {
                return Ok(None);
            }
            // A positive target different from 1 cannot occur on the
            // base=1 fiber. Keep only the guarded logarithmic quotient.
            let lb = log(&base)?;
            let root = c.div(&log(&rhs)?, &lb)?;
            pieces.push(guard(&ne(&lb, &zero)?, &point(root)?)?);
        } else if let Some(exponent) = exponent {
            let is_one = eq(&base, &one)?;
            pieces.push(guard(&is_one, domain)?);
            if positive {
                pieces.push(guard(&c.not(&is_one)?, &point(exponent)?)?);
            } else {
                let is_zero = eq(&base, &zero)?;
                let unit = eq(&abs(&base)?, &one)?;
                let finite = finite(&base)?;
                let unique = and(vec![finite.clone(), c.not(&is_zero)?, c.not(&unit)?])?;
                pieces.push(guard(&unique, &point(exponent.clone())?)?);
                let periodic = and(vec![unit, c.not(&is_one)?])?;
                if !is_false(&periodic) {
                    pieces.push(guard(
                        &periodic,
                        &lattice(c, &exponent, &log(&base)?, domain)?,
                    )?);
                }
                let zero_target = and(vec![
                    is_zero.clone(),
                    c.relational(Compound::StrictGreaterThan, &exponent, &zero)?,
                ])?;
                if !is_false(&zero_target) {
                    let positive_reals = c.interval(&zero, &c.oo(), true, true)?;
                    pieces.push(guard(
                        &zero_target,
                        &c.intersect2(domain, &positive_reals)?,
                    )?);
                }
                pieces.push(guard(
                    &and(vec![is_zero, eq(&exponent, &zero)?])?,
                    &point(zero.clone())?,
                )?);
                if !is_true(&finite) {
                    pieces.push(guard(&and(vec![c.not(&finite)?, eq(f, &zero)?])?, domain)?);
                }
            }
        }
    } else {
        return Ok(None);
    }
    c.set_union(pieces, true).map(Some)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetTransolveContext {
    /// `_transolve(f, symbol, domain)`.
    fn transolve(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
    /// `_solve_exponential(lhs, rhs, symbol, domain)`.
    fn solve_exponential(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr>;
    /// `_is_exponential(f, symbol)`.
    fn is_exponential(&self, f: &Expr, symbol: &Expr) -> bool;
    /// `_solve_logarithm(lhs, rhs, symbol, domain)`.
    fn solve_logarithm(&self, lhs: &Expr, rhs: &Expr, symbol: &Expr, domain: &Expr)
    -> Result<Expr>;
    /// `_is_logarithmic(f, symbol)`.
    fn is_logarithmic(&self, f: &Expr, symbol: &Expr) -> bool;
    /// `_is_lambert(f, symbol)`.
    fn is_lambert(&self, f: &Expr, symbol: &Expr) -> bool;
}

impl SolvesetTransolveContext for crate::Context {
    fn transolve(&self, f: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        let eq = self.relational(Compound::Equality, f, &self.zero())?;
        let mut result = self.condition_set(symbol, &eq, domain)?;
        let (lhs, rhs_s) = self.invert_dom(f, &self.zero(), symbol, domain)?;
        if is_finiteset(&rhs_s) {
            let rhs = self.elements(&rhs_s)[0].clone();
            if is_add(&lhs) {
                result = self.transolve_add(&lhs, &rhs, symbol, domain)?;
            }
        } else {
            result = rhs_s;
        }
        Ok(result)
    }
    fn solve_exponential(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr> {
        let d = self.sub(lhs, rhs)?;
        let eq = self.relational(Compound::Equality, &d, &self.zero())?;
        let unsolved = self.condition_set(symbol, &eq, domain)?;
        let newlhs = self.powdenest(lhs);
        if *lhs != newlhs {
            let neweq = self.factor(&self.sub(&newlhs, rhs)?, &[])?;
            if neweq != d {
                return self.solveset_inner(&neweq, symbol, domain, false);
            }
        }
        if !(is_add(lhs) && lhs.args().len() == 2) {
            return Ok(unsolved);
        }
        if !rhs.is_zero() {
            return Ok(unsolved);
        }
        let mut terms = crate::order::sympy_args(lhs);
        crate::order::ordered(&mut terms);
        let (a, b) = (terms[0].clone(), terms[1].clone());
        let dep = |t: &Expr| {
            if matches!(t.node(), Node::Mul(_)) {
                self.indep_mul(t, symbol).1
            } else if has(t, symbol) {
                t.clone()
            } else {
                self.one()
            }
        };
        let (a_base, a_exp) = self.as_base_exp(&dep(&a));
        let (b_base, b_exp) = self.as_base_exp(&dep(&b));
        let z = self.zero();
        let conditions = if self.is_real_domain(domain)? {
            let ia = self.func(Func::Im, &[a_exp])?;
            let ib = self.func(Func::Im, &[b_exp])?;
            self.and_or(
                true,
                vec![
                    self.relational(Compound::StrictGreaterThan, &a_base, &z)?,
                    self.relational(Compound::StrictGreaterThan, &b_base, &z)?,
                    self.relational(Compound::Equality, &ia, &z)?,
                    self.relational(Compound::Equality, &ib, &z)?,
                ],
            )?
        } else {
            self.and_or(
                true,
                vec![
                    self.relational(Compound::Unequality, &a_base, &z)?,
                    self.relational(Compound::Unequality, &b_base, &z)?,
                ],
            )?
        };
        let la = self.func(Func::Log, &[a])?;
        let lb = self.func(Func::Log, &[self.neg(&b)?])?;
        let l = self.expand_log_full(&la, true, true, false)?;
        let r = self.expand_log_full(&lb, true, true, false)?;
        let solutions = self.solveset_inner(&self.sub(&l, &r)?, symbol, domain, false)?;
        self.condition_set(symbol, &conditions, &solutions)
    }
    fn is_exponential(&self, f: &Expr, symbol: &Expr) -> bool {
        let mut rv = false;
        for t in term_factors(self, f) {
            if !self.free_symbols(&t).contains(symbol) {
                continue;
            }
            let pow_ok =
                matches!(t.node(), Node::Pow([b, _]) if !self.free_symbols(b).contains(symbol));
            if pow_ok || is_func(&t, Func::Exp) {
                rv = true;
            } else {
                return false;
            }
        }
        rv
    }
    fn solve_logarithm(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        symbol: &Expr,
        domain: &Expr,
    ) -> Result<Expr> {
        let new_lhs = self.logcombine(lhs, true);
        if new_lhs == *lhs {
            let f = self.sub(lhs, rhs)?;
            return self.solveset_inner(&f, symbol, domain, false);
        }
        // log(a) + log(b) = log(a*b) + 2*pi*I*k with an integer k that
        // depends on the point. The exponential of the equation holds for
        // any k, so it has all the solutions, and others to sort out.
        let combined = if is_func(&new_lhs, Func::Log) {
            let target = self.func(Func::Exp, std::slice::from_ref(rhs))?;
            self.sub(&new_lhs.args()[0], &target)?
        } else {
            self.sub(&new_lhs, rhs)?
        };
        let candidates = if has(&combined, symbol) {
            self.solveset_inner(&combined, symbol, domain, false)?
        } else if vanishes(self, &combined)? == Some(false) {
            return Ok(self.empty_set());
        } else {
            domain.clone()
        };
        solutions_among(
            self,
            &self.sub(lhs, rhs)?,
            symbol,
            &candidates,
            domain,
            false,
        )
    }
    fn is_logarithmic(&self, f: &Expr, symbol: &Expr) -> bool {
        let mut rv = false;
        for term in self.make_add_args(f) {
            let mut saw_log = false;
            for t in self.make_mul_args(&term) {
                if !self.free_symbols(&t).contains(symbol) {
                    continue;
                }
                if is_func(&t, Func::Log) {
                    if saw_log {
                        return false;
                    }
                    saw_log = true;
                } else {
                    return false;
                }
            }
            if saw_log {
                rv = true;
            }
        }
        rv
    }
    fn is_lambert(&self, f: &Expr, symbol: &Expr) -> bool {
        let fs = term_factors(self, &self.expand_(f));
        let with_sym: Vec<&Expr> = fs.iter().filter(|a| has(a, symbol)).collect();
        let no_of_symbols = with_sym.len();
        let no_of_trig = fs.iter().filter(|a| has_where(a, is_trig_or_hyp)).count();
        if is_add(f) && no_of_symbols >= 2 {
            let lambert_func = |a: &Expr| is_func(a, Func::Log) || is_trig_or_hyp(a);
            if with_sym.iter().any(|a| lambert_func(a)) {
                if no_of_trig < no_of_symbols {
                    return true;
                }
            } else if with_sym.iter().any(|a| {
                (matches!(a.node(), Node::Pow(_)) || exp_arg(a).is_some())
                    && has(&self.as_base_exp(a).1, symbol)
            }) {
                return true;
            }
        }
        false
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetTransolveContextInternal {
    fn transolve_add(&self, lhs: &Expr, rhs: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr>;
}

impl SolvesetTransolveContextInternal for crate::Context {
    fn transolve_add(&self, lhs: &Expr, rhs: &Expr, symbol: &Expr, domain: &Expr) -> Result<Expr> {
        if self.is_exponential(lhs, symbol) {
            return self.solve_exponential(lhs, rhs, symbol, domain);
        }
        if self.is_logarithmic(lhs, symbol) {
            return self.solve_logarithm(lhs, rhs, symbol, domain);
        }
        let d = self.sub(lhs, rhs)?;
        let eq = self.relational(Compound::Equality, &d, &self.zero())?;
        self.condition_set(symbol, &eq, domain)
    }
}
