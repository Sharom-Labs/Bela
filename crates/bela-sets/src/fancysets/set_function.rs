//! `_set_function(f, x)` for a `Lambda` `f` (`sympy/sets/handlers/functions.py`):
//! the image of the set `x` under `f`, `None` when no rule applies, or a
//! `TypeError` when `f` takes another number of arguments.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::Number;
use crate::set_node::is_true;
use crate::set_node::set_kind;

fn has_float(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.as_number(), Some(Number::Float(_))))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsSetFunctionContext {
    /// `match_real_imag(expr)`: `(re, im)` of `re + I*im` with real parts.
    fn match_real_imag_parts(&self, e: &Expr) -> Result<(Option<Expr>, Option<Expr>)>;
    /// `e.as_coefficient(x)`: `c` with `e == c*x`, `c` free of `x`.
    fn as_coefficient_of(&self, e: &Expr, x: &Expr) -> Option<Expr>;
}

impl FancysetsSetFunctionContext for crate::Context {
    fn match_real_imag_parts(&self, e: &Expr) -> Result<(Option<Expr>, Option<Expr>)> {
        crate::install();
        let i = self.imaginary_unit();
        let (r, im) = self.indep_add(e, &i);
        if im.is_zero() && facts(&r).real() == Some(true) {
            return Ok((Some(r), Some(im)));
        }
        let Some(im) = self.as_coefficient_of(&im, &i) else {
            return Ok((None, None));
        };
        if !im.is_zero() && facts(&im).real() == Some(true) && facts(&r).real() == Some(true) {
            return Ok((Some(r), Some(im)));
        }
        Ok((None, None))
    }
    fn as_coefficient_of(&self, e: &Expr, x: &Expr) -> Option<Expr> {
        crate::install();
        let r = self.extract_multiplicatively(e, x)?;
        let has = crate::traverse::post_order(std::slice::from_ref(&r)).contains(x);
        (!r.is_zero() && !has).then_some(r)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsSetFunctionContextInternal {
    /// `_set_function(f, x)`.
    fn set_function(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `ImageSet(Lambda(_x, f(_x)), x)`, with `_x` the plain `Symbol('x')`.
    fn set_function_generic(&self, f: &Expr, x: &Expr) -> Result<Expr>;
    /// `is_function_invertible_in_set(f, x)` for a `Lambda`: monotonic.
    fn is_function_invertible_in_set(&self, f: &Expr) -> Result<Option<bool>>;
    /// `_set_function(Lambda, Interval)`.
    fn set_function_interval(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `_set_function(Lambda, Range)`.
    fn set_function_range(&self, f: &Expr, r: &Expr) -> Result<Option<Expr>>;
    /// `_set_function(Lambda, Integers)`: a linear map in a canonical form.
    fn set_function_integers(&self, f: &Expr) -> Result<Option<Expr>>;
    /// `_set_function(Lambda, Naturals)`.
    fn set_function_naturals(&self, f: &Expr, s: &Expr) -> Result<Option<Expr>>;
}

impl FancysetsSetFunctionContextInternal for crate::Context {
    fn set_function(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        crate::install();
        use Compound as K;
        match set_kind(x) {
            Some(K::FiniteSet) => {
                let mut v = vec![];
                for e in self.elements(x).to_vec() {
                    v.push(self.lambda_call1(f, &e)?);
                }
                self.finite_set(v, true).map(Some)
            }
            Some(K::Interval | K::Reals) => {
                let (_, e) = self.lambda_parts(f)?;
                if set_kind(x) == Some(K::Reals) && !crate::build::logic::is_expr(&e) {
                    return Ok(None);
                }
                self.set_function_interval(f, x)
            }
            Some(K::Union) => {
                let mut parts = vec![];
                for a in x.args() {
                    parts.push(self.imageset(f, vec![a.clone()])?);
                }
                self.set_union(parts, true).map(Some)
            }
            Some(K::Intersection) => {
                if self.is_function_invertible_in_set(f)? == Some(true) {
                    let mut parts = vec![];
                    for a in x.args() {
                        parts.push(self.imageset(f, vec![a.clone()])?);
                    }
                    return self.set_intersection(parts, true).map(Some);
                }
                self.set_function_generic(f, x).map(Some)
            }
            Some(K::EmptySet) => Ok(Some(x.clone())),
            Some(K::Range) => self.set_function_range(f, x),
            Some(K::Integers) => self.set_function_integers(f),
            Some(K::Naturals | K::Naturals0) => self.set_function_naturals(f, x),
            _ => self.set_function_generic(f, x).map(Some),
        }
    }
    fn set_function_generic(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        let v = self.symbol("x");
        let body = self.lambda_call1(f, &v)?;
        let lam = self.lambda1(&v, &body)?;
        self.imageset_new(&lam, vec![x.clone()])
    }
    fn is_function_invertible_in_set(&self, f: &Expr) -> Result<Option<bool>> {
        let u = self.dummy(Some("u"), &[], None)?;
        let fu = self.lambda_call1(f, &u)?;
        let d = self.diff1(&fu, &u)?;
        let z = self.zero();
        let gt = self.relational(Compound::StrictGreaterThan, &d, &z)?;
        let lt = self.relational(Compound::StrictLessThan, &d, &z)?;
        if is_true(&gt) || is_true(&lt) {
            return Ok(Some(true));
        }
        Ok(None)
    }
    fn set_function_interval(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let (_, expr) = self.lambda_parts(f)?;
        let vars = self.lambda_variables(f)?;
        if self.free_symbols(&expr).len() > 1 || vars.len() != 1 {
            return Ok(None);
        }
        let var = vars[0].clone();
        if facts(&var).real() != Some(true) {
            let d = self.dummy(None, &[(crate::assume::Fact::Real, true)], None)?;
            let e = self.subs(&expr, &var, &d)?;
            if facts(&e).real() == Some(false) {
                return Ok(None);
            }
        }
        let iv = self.iv(x).expect("interval");
        if let Node::Func(Func::Piecewise, pairs) = expr.node() {
            let mut result = self.empty_set();
            let mut domain_set = x.clone();
            for pair in pairs.iter() {
                let (p_expr, p_cond) = (&pair.args()[0], &pair.args()[1]);
                let intrvl = if is_true(p_cond) {
                    domain_set.clone()
                } else {
                    let s = self.as_set(p_cond)?;
                    self.intersect2(&domain_set, &s)?
                };
                let image = if matches!(p_expr.node(), Node::Number(_)) {
                    self.finite_set(vec![p_expr.clone()], true)?
                } else {
                    let lam = self.lambda1(&var, p_expr)?;
                    self.imageset(&lam, vec![intrvl.clone()])?
                };
                result = self.union2(&result, &image)?;
                domain_set = self.set_complement(&domain_set, &intrvl, true)?;
                if set_kind(&domain_set) == Some(Compound::EmptySet) {
                    break;
                }
            }
            return Ok(Some(result));
        }
        if !crate::build::compare::is_comparable(&iv.start)
            || !crate::build::compare::is_comparable(&iv.end)
        {
            return Ok(None);
        }
        let sing_set = match self.singularities(&expr, &var, x) {
            Ok(s) => s,
            Err(Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut sing = match set_kind(&sing_set) {
            Some(Compound::EmptySet) => vec![],
            Some(Compound::FiniteSet) => self.elements(&sing_set).to_vec(),
            _ => {
                return Err(Error::Unsupported(format!(
                    "the image of an interval with singularities {}",
                    crate::display::to_str(&sing_set)
                )));
            }
        };
        if sing.len() > 1 {
            self.sort_numbers(&mut sing)?;
        }
        let start = if iv.lo {
            Some(self.limit(&expr, &var, &iv.start, "+")?)
        } else if !sing.contains(&iv.start) {
            Some(self.lambda_call1(f, &iv.start)?)
        } else {
            None
        };
        let end = if iv.ro {
            Some(self.limit(&expr, &var, &iv.end, "-")?)
        } else if !sing.contains(&iv.end) {
            Some(self.lambda_call1(f, &iv.end)?)
        } else {
            None
        };
        if sing.is_empty() {
            let (Some(s0), Some(e0)) = (start, end) else {
                return Err(Error::Unsupported("unbound interval ends".into()));
            };
            let d = self.diff1(&expr, &var)?;
            let complexes = self.set_singleton(Compound::Complexes);
            let soln = crate::ext::solve::solveset(self, &d, &var, &complexes)?;
            let solns = match set_kind(&soln) {
                Some(Compound::FiniteSet) => self.elements(&soln).to_vec(),
                Some(Compound::EmptySet) => vec![],
                _ => return Ok(None),
            };
            let mut values = vec![(s0.clone(), !iv.lo), (e0.clone(), !iv.ro)];
            for i in &solns {
                match facts(i).real() {
                    Some(false) => {}
                    Some(true) => {
                        if self.set_in(x, i)? {
                            values.push((self.lambda_call1(f, i)?, true));
                        }
                    }
                    None => return Ok(None),
                }
            }
            // A complex value: the image has no simpler form. The product with
            // an infinite factor is no such function.
            let infinite = |e: &Expr| {
                matches!(
                    e.node(),
                    crate::Node::Special(
                        crate::Special::Infinity
                            | crate::Special::NegativeInfinity
                            | crate::Special::ComplexInfinity
                            | crate::Special::NaN
                    )
                )
            };
            if values
                .iter()
                .any(|(v, _)| !crate::build::compare::is_comparable(v))
                && !crate::traverse::post_order(std::slice::from_ref(&expr))
                    .iter()
                    .any(infinite)
            {
                return Ok(None);
            }
            // The values have an order, or this raises.
            let all: Vec<Expr> = values.iter().map(|(v, _)| v.clone()).collect();
            self.func(Func::Min, &all)?;
            self.func(Func::Max, &all)?;
            self.rel_truth(&self.relational(Compound::LessThan, &s0, &e0)?)?;
            return crate::attained::interval_between(self, &values);
        }
        let first = self.interval(&iv.start, &sing[0], iv.lo, true)?;
        let mut parts = vec![self.imageset(f, vec![first])?];
        let mut mids = vec![];
        for w in sing.windows(2) {
            let i = self.interval(&w[0], &w[1], true, true)?;
            mids.push(self.imageset(f, vec![i])?);
        }
        parts.push(self.set_union(mids, true)?);
        let last = self.interval(sing.last().unwrap(), &iv.end, true, iv.ro)?;
        let a = self.union2(&parts[0], &parts[1])?;
        let b = self.imageset(f, vec![last])?;
        self.union2(&a, &b).map(Some)
    }
    fn set_function_range(&self, f: &Expr, r: &Expr) -> Result<Option<Expr>> {
        let a = r.args();
        match self.is_eq(&a[0], &a[1]) {
            None => {
                return Err(Error::InvalidArgument(
                    "cannot tell if Range is null or not".into(),
                ));
            }
            Some(true) => return Ok(Some(self.empty_set())),
            Some(false) => {}
        }
        let (_, expr) = self.lambda_parts(f)?;
        if !crate::build::logic::is_expr(&expr) {
            return Ok(None);
        }
        let size = self.range_size(r)?;
        if size.is_one() {
            let first = self.range_getitem(r, 0)?;
            let v = self.lambda_call1(f, &first)?;
            return self.finite_set(vec![v], true).map(Some);
        }
        if matches!(f.node(), Node::Compound(Compound::IdentityFunction, _)) {
            return Ok(Some(r.clone()));
        }
        let x = self.lambda_variables(f)?[0].clone();
        let d = self.diff1(&expr, &x)?;
        if !self.free_symbols(&expr).contains(&x) || self.free_symbols(&d).contains(&x) {
            return Ok(None);
        }
        let (start, step) = (&a[0], &a[2]);
        let arg = if facts(start).finite() == Some(true) {
            self.add([self.mul([step.clone(), x.clone()])?, start.clone()])?
        } else {
            let last = self.range_getitem(r, -1)?;
            self.add([self.mul([self.neg(step)?, x.clone()])?, last])?
        };
        let big_f = self.lambda_call1(f, &arg)?;
        let big_f = self.expand_mul_deep(&big_f);
        if big_f != expr {
            let lam = self.lambda1(&x, &big_f)?;
            let rr = self.range_new(&[self.zero(), size, self.one()])?;
            return self.imageset(&lam, vec![rr]).map(Some);
        }
        Ok(None)
    }
    fn set_function_integers(&self, f: &Expr) -> Result<Option<Expr>> {
        let (_, fexpr) = self.lambda_parts(f)?;
        if !crate::build::logic::is_expr(&fexpr) {
            return Ok(None);
        }
        let n = self.lambda_variables(f)?[0].clone();
        let mut expr = fexpr.clone();
        if expr == self.func(Func::Abs, std::slice::from_ref(&n))? {
            return Ok(Some(self.set_singleton(Compound::Naturals0)));
        }
        let c = self.lambda_call1(f, &self.zero())?;
        let fx = self.sub(&self.lambda_call1(f, &n)?, &c)?;
        let f_x = self.sub(&self.lambda_call1(f, &self.neg(&n)?)?, &c)?;
        let neg_count = |e: &Expr| {
            self.make_add_args(e)
                .iter()
                .filter(|t| self.could_extract_minus_sign(t))
                .count()
        };
        if neg_count(&f_x) < neg_count(&fx) {
            expr = self.add([f_x, c])?;
        }
        let wa = self.wild("a", &[], vec![n.clone()], vec![])?;
        let wb = self.wild("b", &[], vec![n.clone()], vec![])?;
        let pat = self.add([self.mul([wa.clone(), n.clone()])?, wb.clone()])?;
        let m = self.pattern_match(&expr, &pat, false)?;
        if let Some(m) = m.filter(|m| !m.0.is_empty()) {
            let get = |w: &Expr| m.0.iter().find(|(k, _)| k == w).map(|(_, v)| v.clone());
            let a = get(&wa).ok_or_else(|| Error::KeyExpr(wa.clone()))?;
            // Match the dictionary accesses and short-circuit order, rather
            // than filling a missing wildcard with zero. A NaN affine match
            // can bind a but omit b, and SymPy raises at match[b].
            let b = if !a.is_zero() && !has_float(&a) {
                Some(get(&wb).ok_or_else(|| Error::KeyExpr(wb.clone()))?)
            } else {
                None
            };
            if let Some(mut b) = b.filter(|b| !has_float(b)) {
                if a.is_one() || a == self.int(-1) {
                    let nonint: Vec<Expr> = self
                        .make_add_args(&b)
                        .into_iter()
                        .filter(|bi| facts(bi).integer() != Some(true))
                        .collect();
                    b = self.add(nonint)?;
                }
                if crate::assume::is_number(&b) && facts(&a).real() == Some(true) {
                    if let (Some(br), Some(bi)) = self.match_real_imag_parts(&b)?
                        && crate::build::compare::is_comparable(&br)
                        && crate::build::compare::is_comparable(&a)
                    {
                        let br = self.func(Func::Mod, &[br, a.clone()])?;
                        b = self.add([br, self.mul([self.imaginary_unit(), bi])?])?;
                    }
                } else if crate::assume::is_number(&b) && facts(&a).imaginary() == Some(true) {
                    if let (Some(br), Some(bi)) = self.match_real_imag_parts(&b)? {
                        let ai = self.div(&a, &self.imaginary_unit())?;
                        if !bi.is_zero()
                            && crate::build::compare::is_comparable(&bi)
                            && crate::build::compare::is_comparable(&ai)
                        {
                            let bi = self.func(Func::Mod, &[bi, ai])?;
                            b = self.add([br, self.mul([self.imaginary_unit(), bi])?])?;
                        }
                    }
                }
                expr = self.add([self.mul([a, n.clone()])?, b])?;
            }
        }
        if expr != fexpr {
            let lam = self.lambda1(&n, &expr)?;
            return self
                .imageset_new(&lam, vec![self.set_singleton(Compound::Integers)])
                .map(Some);
        }
        Ok(None)
    }
    fn set_function_naturals(&self, f: &Expr, s: &Expr) -> Result<Option<Expr>> {
        let (_, expr) = self.lambda_parts(f)?;
        if !crate::build::logic::is_expr(&expr) {
            return Ok(None);
        }
        let x = self.lambda_variables(f)?[0].clone();
        let free = self.free_symbols(&expr);
        if free.iter().any(|v| *v != x) {
            return Ok(None);
        }
        let naturals = set_kind(s) == Some(Compound::Naturals);
        if expr == self.func(Func::Abs, std::slice::from_ref(&x))? {
            return Ok(Some(if naturals {
                s.clone()
            } else {
                self.set_singleton(Compound::Naturals0)
            }));
        }
        let step = self.expr_coeff(&expr, &x);
        let mut c = self.subs(&expr, &x, &self.zero())?;
        let is_int = |e: &Expr| matches!(e.as_number(), Some(Number::Integer(_)));
        if is_int(&c)
            && is_int(&step)
            && expr == self.add([self.mul([step.clone(), x.clone()])?, c.clone()])?
        {
            if naturals {
                c = self.add([c, step.clone()])?;
            }
            if step.is_zero() {
                return self.finite_set(vec![c], true).map(Some);
            }
            let pos = matches!(step.as_number(), Some(n) if n.is_positive());
            if pos {
                if step.is_one() {
                    if c.is_zero() {
                        return Ok(Some(self.set_singleton(Compound::Naturals0)));
                    } else if c.is_one() {
                        return Ok(Some(self.set_singleton(Compound::Naturals)));
                    }
                }
                return self.range_new(&[c, self.oo(), step]).map(Some);
            }
            return self.range_new(&[c, self.neg_oo(), step]).map(Some);
        }
        Ok(None)
    }
}
