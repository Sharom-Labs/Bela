//! An antiderivative in exponentials, `R + sum(r_j*log(q_j))` with rational
//! functions `R` and `q_j` of them and constants `r_j`, in real functions.
//!
//! With `F` also its conjugate is an antiderivative of a real integrand, so
//! `(F + conjugate(F))/2` is one. The irreducible factors `p` of the `q_j` give
//! terms `r*log(p)`, and with `r = a + b*I` the real part of one is
//!
//! - `a*log(t) - b*s*u/2` for `p = exp(I*s*u/2)*t` with a real `t`, up to a
//!   constant;
//! - `a*log(p*conjugate(p))/2 - b*arg(p)` for any other.
//!
//! `arg(p)` is `k*u + atan(im(q)/re(q))` for `q = exp(-I*k*u)*p` with any `k`. It
//! has no jump where `re(q)` keeps its sign, for example where one term of `p`
//! is larger than all others together. That term is the one to divide by.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polys::domain::Dom;
use bela_polytools::options::PolyOpts;
use bela_polytools::poly::Poly;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_rational::BigRational;
use num_traits::{ToPrimitive as _, Zero as _};

use super::emission::Field;
use super::polynomial::{Gaussian, Laurent};
use super::rewrite::{Part, parts, product, variables};
use super::{Kind, Variable};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::has;
use crate::hash::ExprMap;
use crate::risch::poly as P;
use crate::traverse::post_order;

/// `found`, an antiderivative of a real function with symbols for the
/// exponentials of constants, in real functions.
pub(super) fn real_form(
    c: &Context,
    found: &Expr,
    x: &Expr,
    constants: Vec<Variable>,
) -> Option<Expr> {
    let is_exp = |n: &Expr| matches!(n.node(), Node::Func(Func::Exp, _));
    let nodes = post_order(std::slice::from_ref(found));
    let exponentials: Vec<Expr> = nodes.into_iter().filter(is_exp).collect();
    let exponents: Vec<Vec<Part>> = exponentials
        .iter()
        .map(|e| parts(c, &e.args()[0]))
        .collect::<Option<_>>()?;
    let mut all = variables(c, &exponents, x)?;
    let mut symbols: ExprMap<Expr> = ExprMap::default();
    for (e, parts) in exponentials.iter().zip(&exponents) {
        symbols.insert(e.clone(), product(c, parts, &all, |_| false)?);
    }
    let found = c.xreplace_one(found, &symbols);
    all.extend(constants);
    let mut own = c.free_symbols_sorted(&found);
    own.extend(all.iter().flat_map(|v| c.free_symbols_sorted(&v.angle)));
    for s in own {
        if !all.iter().any(|v| v.symbol == s) {
            all.push(Variable {
                has_x: s == *x,
                symbol: s.clone(),
                kind: Kind::Real,
                angle: s,
            });
        }
    }
    let found = without_sums(c, &found, &all)?;
    let field = Field { c, variables: all };
    let (rest, logarithms) = split(c, &found)?;
    let mut parts = Real::new(&field, x);
    for (r, q) in &logarithms {
        parts.add_logarithm(r, q)?;
    }
    parts.finish(&rest)
}

/// `e` with the terms for the roots in place of a sum over the roots of a
/// polynomial, which have to be rational functions of its coefficients and `I`.
fn without_sums(c: &Context, e: &Expr, variables: &[Variable]) -> Option<Expr> {
    let mut map: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Compound(Compound::RootSum, _) = n.node() else {
            continue;
        };
        let [p, lambda, z] = n.args() else {
            return None;
        };
        let [variable, term] = lambda.args() else {
            return None;
        };
        let bound = match variable.node() {
            Node::Compound(..) => variable.args().first()?,
            _ => variable,
        };
        let gens = c.free_symbols_sorted(p);
        let whole = P::poly(c, p, std::slice::from_ref(z)).ok()?;
        let roots = if P::deg(&whole) == 2 {
            roots_of_quadratic(c, &whole, variables)?
        } else {
            let options = PolyOpts {
                gens,
                domain: Some(Dom::QQ_I),
                ..Default::default()
            };
            let mut roots = vec![];
            for (q, _) in c.factor_list_opts(p, false, &options).ok()?.1 {
                let q = P::poly(c, &q, std::slice::from_ref(z)).ok()?;
                match P::deg(&q) {
                    0 => {}
                    1 => roots.push(c.neg_(&c.div_(&P::nth1(c, &q, 0), &P::nth1(c, &q, 1)))),
                    _ => return None,
                }
            }
            roots
        };
        let mut sum = vec![];
        for root in roots {
            sum.push(c.subs_(term, bound, &root).ok()?);
        }
        map.insert(n, c.add_(sum));
    }
    Some(c.xreplace_one(e, &map))
}

/// The two roots, if they are rational functions of the coefficients and `I`.
fn roots_of_quadratic(c: &Context, p: &Poly, variables: &[Variable]) -> Option<Vec<Expr>> {
    let half = c.rat(1.into(), 2.into());
    let middle = c.mul_(vec![c.neg_(&half), c.div_(&P::nth1(c, p, 1), &P::lc(c, p))]);
    let product = c.div_(&P::nth1(c, p, 0), &P::lc(c, p));
    let square = c.sub_(&c.mul_(vec![middle.clone(), middle.clone()]), &product);
    let field = Field {
        c,
        variables: variables.to_vec(),
    };
    let square = field.factored(&c.cancel(&square, &[]).ok()?)?;
    let mut root = square.unit.square_root(c)?;
    for (q, n) in square.factors {
        if n % 2 != 0 {
            return None;
        }
        root = c.mul_(vec![root, c.pow_(&field.symbolic(&q), &c.int(n / 2))]);
    }
    let both = [c.add2_(&middle, &root), c.sub_(&middle, &root)];
    both.iter().map(|r| c.cancel(r, &[]).ok()).collect()
}

/// `R` and the `(r_j, q_j)` of `R + sum(r_j*log(q_j))`.
fn split(c: &Context, e: &Expr) -> Option<(Expr, Vec<(Expr, Expr)>)> {
    let is_log = |n: &Expr| matches!(n.node(), Node::Func(Func::Log, _));
    if !crate::has_node(e, is_log) {
        return Some((e.clone(), vec![]));
    }
    let e = c.expand(e).ok()?;
    let nodes = post_order(std::slice::from_ref(&e));
    let logs: Vec<Expr> = nodes.into_iter().filter(is_log).collect();
    let lines = c.linear_coeffs(&e, &logs)?;
    let (rest, coefficients) = lines.split_last()?;
    if lines.iter().any(|k| crate::has_node(k, is_log)) {
        return None;
    }
    let arguments = logs.iter().map(|l| l.args()[0].clone());
    Some((
        rest.clone(),
        coefficients.iter().cloned().zip(arguments).collect(),
    ))
}

/// `(r - conjugate)/(2*I)`.
fn imaginary_part(c: &Context, r: &Expr, conjugate: &Expr) -> Option<Expr> {
    let twice = c.mul_(vec![c.int(2), c.special(Special::ImaginaryUnit)]);
    c.cancel(&c.div_(&c.sub_(r, conjugate), &twice), &[]).ok()
}

/// The real part while it is put together.
struct Real<'a> {
    field: &'a Field<'a>,
    x: &'a Expr,
    /// The irreducible factors in logarithms with their coefficients.
    logarithms: Vec<(Laurent, Expr)>,
    /// The multiple of the angle of each variable. Those without `x` are
    /// constants.
    linear: Vec<Expr>,
    terms: Vec<Expr>,
}

impl<'a> Real<'a> {
    fn new(field: &'a Field<'a>, x: &'a Expr) -> Self {
        Self {
            field,
            x,
            logarithms: vec![],
            linear: vec![field.c.zero(); field.variables.len()],
            terms: vec![],
        }
    }

    /// Adds `k` times the angles of one kind with these multiples.
    fn add_angle(&mut self, k: &Expr, multiples: &[i64], kind: Kind) {
        let c = self.field.c;
        let each = self.linear.iter_mut().zip(multiples);
        for ((sum, n), v) in each.zip(&self.field.variables) {
            if *n != 0 && v.kind == kind && v.has_x {
                *sum = c.add2_(sum, &c.mul_(vec![c.int(*n), k.clone()]));
            }
        }
    }

    fn depends_on_x(&self, e: &Expr) -> bool {
        let variables = self.field.variables.iter();
        variables.filter(|v| v.has_x).any(|v| has(e, &v.symbol))
    }

    /// Collects `r*log(q)` by irreducible factors of `q`.
    fn add_logarithm(&mut self, r: &Expr, q: &Expr) -> Option<()> {
        let c = self.field.c;
        if self.depends_on_x(r) {
            return None;
        }
        for (p, n) in self.field.factored(q)?.factors {
            if !p.has(|i| self.field.variables[i].has_x) {
                continue;
            }
            let r = c.mul_(vec![c.int(n), r.clone()]);
            let conjugate = p.conjugate(&self.field.variables);
            if let Some((_, sum)) = self.logarithms.iter_mut().find(|(q, _)| *q == p) {
                *sum = c.add2_(sum, &r);
                continue;
            }
            // The real part of r*log(p) is that of conjugate(r)*log(conjugate(p)).
            let mut known = self.logarithms.iter_mut();
            let found = known.find_map(|(q, sum)| Some((conjugate.ratio(q)?.1, sum)));
            let Some((shift, sum)) = found else {
                self.logarithms.push((p, r));
                continue;
            };
            let other = self.field.conjugate(&r);
            *sum = c.add2_(sum, &other);
            self.add_angle(&imaginary_part(c, &r, &other)?, &shift, Kind::Phase);
        }
        Some(())
    }

    fn finish(mut self, rest: &Expr) -> Option<Expr> {
        let (field, c) = (self.field, self.field.c);
        let half = c.rat(1.into(), 2.into());
        // Factors that make a function of a whole angle only in pairs, by the
        // coefficient of their logarithms.
        let mut odd: Vec<(Expr, Laurent)> = vec![];
        let mut logarithms = field.merged(std::mem::take(&mut self.logarithms));
        while let Some((p, r)) = logarithms.pop() {
            let conjugate = field.conjugate(&r);
            let real = c.cancel(&c.mul_(vec![half.clone(), c.add2_(&r, &conjugate)]), &[]);
            let (real, imaginary) = (real.ok()?, imaginary_part(c, &r, &conjugate)?);
            let complex = p.is_complex(&field.variables);
            match p.symmetric(&field.variables) {
                Some(s) => {
                    let kind = if complex { Kind::Phase } else { Kind::Growth };
                    let by = if complex {
                        c.neg_(&imaginary)
                    } else {
                        real.clone()
                    };
                    if s.shift.iter().all(|n| n % 2 == 0) {
                        let (_, t) = field.centered(&p, &s)?;
                        self.add_real_logarithm(&real, t)?;
                    } else if complex {
                        match odd.iter_mut().find(|(k, _)| *k == real) {
                            Some((_, q)) => *q = q.times(&p),
                            None => odd.push((real, p)),
                        }
                    } else {
                        // The logarithm of the exponentials as they are.
                        let (_, t) = field.real(&p);
                        self.add_real_logarithm(&real, t)?;
                        continue;
                    }
                    self.add_angle(&c.mul_(vec![half.clone(), by]), &s.shift, kind);
                }
                None if !complex => {
                    let (_, t) = field.real(&p);
                    self.add_real_logarithm(&real, t)?;
                }
                None => {
                    if !real.is_zero() {
                        let norm = p.times(&p.conjugate(&field.variables));
                        logarithms.push((norm, c.mul_(vec![half.clone(), real])));
                    }
                    if !imaginary.is_zero() {
                        self.add_argument(&imaginary, &p)?;
                    }
                }
            }
        }
        for (k, p) in odd {
            let even = p.symmetric(&field.variables)?;
            if let Some((_, t)) = field.centered(&p, &even) {
                self.add_real_logarithm(&k, t)?;
            } else {
                let square = p.times(&p);
                let s = square.symmetric(&field.variables)?;
                let (_, t) = field.centered(&square, &s)?;
                self.add_real_logarithm(&c.mul_(vec![half.clone(), k]), t)?;
            }
        }
        let mut powers: Vec<(usize, Expr)> = vec![];
        let summands = match rest.node() {
            Node::Add(terms) => terms.to_vec(),
            _ => vec![rest.clone()],
        };
        for term in summands {
            for (n, k) in field.by_powers(&term, self.x)? {
                match powers.iter_mut().find(|(m, _)| *m == n) {
                    Some((_, sum)) => *sum = c.add2_(sum, &k),
                    None => powers.push((n, k)),
                }
            }
        }
        for (_, k) in &mut powers {
            *k = field.real_part(k)?;
        }
        for (k, v) in std::mem::take(&mut self.linear)
            .iter()
            .zip(&field.variables)
        {
            let slope = c.div_(&v.angle, self.x);
            if has(&slope, self.x) {
                let k = field.real_quotient(k)?;
                self.terms.push(c.mul_(vec![k, v.angle.clone()]));
            } else if !k.is_zero() {
                let k = c.mul_(vec![k.clone(), slope]);
                match powers.iter_mut().find(|(n, _)| *n == 1) {
                    Some((_, sum)) => *sum = c.add2_(sum, &k),
                    None => powers.push((1, k)),
                }
            }
        }
        for (n, k) in powers {
            let k = if n == 0 { self.balanced(&k)? } else { k };
            let power = c.pow_(self.x, &c.int(i64::try_from(n).ok()?));
            self.terms
                .push(c.mul_(vec![field.real_quotient(&k)?, power]));
        }
        Some(c.add_(self.terms))
    }

    fn add_real_logarithm(&mut self, k: &Expr, argument: Expr) -> Option<()> {
        let c = self.field.c;
        if !k.is_zero() {
            let log = c.func_(Func::Log, vec![argument]);
            self.terms
                .push(c.mul_(vec![self.field.real_quotient(k)?, log]));
        }
        Some(())
    }

    /// Adds `-b*arg(p)`.
    fn add_argument(&mut self, b: &Expr, p: &Laurent) -> Option<()> {
        let (field, c) = (self.field, self.field.c);
        let best = arguments(field, p)
            .into_iter()
            .min_by_key(|a| (a.jumps, a.over.0.len() + a.under.0.len()))?;
        let ratio = c.div_(&field.symbolic(&best.over), &field.symbolic(&best.under));
        let ratio = field.real_quotient(&ratio)?;
        let b = c.neg_(b);
        self.add_angle(&b, &best.shift, Kind::Phase);
        let atan = c.func_(Func::Atan, vec![ratio]);
        self.terms
            .push(c.mul_(vec![field.real_quotient(&b)?, atan]));
        Some(())
    }

    /// A rational function of one hyperbolic exponential minus the mean of its
    /// limits: `coth(u)` for `2/(exp(2*u) - 1)`.
    fn balanced(&self, e: &Expr) -> Option<Expr> {
        let (field, c) = (self.field, self.field.c);
        let mut with_x = field.variables.iter().filter(|v| v.has_x);
        let (Some(v), None) = (with_x.find(|v| has(e, &v.symbol)), {
            let mut others = field.variables.iter().filter(|v| v.has_x);
            others.find(|v| v.kind != Kind::Growth && has(e, &v.symbol))
        }) else {
            return Some(e.clone());
        };
        let (n, d) = c.as_numer_denom(&c.cancel(e, &[]).ok()?);
        let gens = std::slice::from_ref(&v.symbol);
        let (n, d) = (P::poly(c, &n, gens).ok()?, P::poly(c, &d, gens).ok()?);
        let low = P::nth1(c, &d, 0);
        if low.is_zero() || P::deg(&n) > P::deg(&d) {
            return Some(e.clone());
        }
        let at_zero = c.div_(&P::nth1(c, &n, 0), &low);
        let at_infinity = c.div_(&P::nth1(c, &n, P::deg(&d)), &P::lc(c, &d));
        let mean = c.mul_(vec![
            c.rat(1.into(), 2.into()),
            c.add2_(&at_zero, &at_infinity),
        ]);
        Some(c.sub_(e, &mean))
    }
}

/// `arg(p) = shift*angle + atan(over/under)` up to a constant.
struct Argument {
    shift: Vec<i64>,
    over: Laurent,
    under: Laurent,
    /// At how many of the points tried `under` has the other sign.
    jumps: usize,
}

/// The ways to write `arg(p)`, one for each phase in `p` with `x`.
fn arguments(field: &Field, p: &Laurent) -> Vec<Argument> {
    let variables = &field.variables;
    let is_turn = |i: usize| variables[i].kind == Kind::Phase && variables[i].has_x;
    let mut keys: Vec<Vec<i64>> = vec![];
    for a in p.0.keys() {
        let key = a.iter().enumerate();
        let key = key.map(|(i, n)| if variables[i].has_x { *n } else { 0 });
        let key: Vec<i64> = key.collect();
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    let mut out = vec![];
    for key in keys {
        // The coefficient of this power, whose conjugate makes the term real.
        let own = p.0.iter().filter_map(|(a, k)| {
            let mut left = a.clone();
            for (i, n) in key.iter().enumerate() {
                if variables[i].has_x {
                    if a[i] != *n {
                        return None;
                    }
                    left[i] = 0;
                }
            }
            Some((left, k.clone()))
        });
        let own = Laurent::from_terms(own);
        let shift: Vec<i64> = key
            .iter()
            .enumerate()
            .map(|(i, n)| if is_turn(i) { *n } else { 0 })
            .collect();
        let back: Vec<i64> = shift.iter().map(|n| -n).collect();
        let q = p
            .times(&own.conjugate(variables))
            .times_term(&back, &Gaussian::one());
        let conjugate = q.conjugate(variables);
        let half = BigRational::new(1.into(), 2.into());
        let real = Gaussian::real(half.clone());
        let zero = field.zero_shift();
        let under = q.plus(&conjugate).times_term(&zero, &real);
        let minus =
            conjugate.times_term(&zero, &Gaussian::real(-BigRational::from_integer(1.into())));
        let by = Gaussian::new(BigRational::zero(), -half);
        let over = q.plus(&minus).times_term(&zero, &by);
        if under.0.is_empty() || over.0.is_empty() {
            continue;
        }
        // arg(I*q) = arg(q) + pi/2.
        let turned = over.times_term(&zero, &Gaussian::real(-BigRational::from_integer(1.into())));
        for (over, under) in [(over, under.clone()), (under, turned)] {
            out.push(Argument {
                shift: shift.clone(),
                jumps: sign_changes(field, &under),
                over,
                under,
            });
        }
    }
    out
}

/// At how many of a set of points a real `p` has the less common sign, over a
/// few choices of the constants.
fn sign_changes(field: &Field, p: &Laurent) -> usize {
    const POINTS: usize = 60;
    const CONSTANTS: usize = 4;
    let terms: Vec<_> =
        p.0.iter()
            .map(|(a, k)| {
                (
                    a,
                    k.re.to_f64().unwrap_or(0.0),
                    k.im.to_f64().unwrap_or(0.0),
                )
            })
            .collect();
    let mut changes = 0;
    let mut positive = 0;
    for j in 0..CONSTANTS * POINTS {
        // An additive sequence for each variable.
        let at = |i: usize| -> f64 {
            let step = [0.618_034, 0.414_214, 0.732_051, 0.236_068, 0.645_751][i % 5];
            let j = if field.variables[i].has_x {
                j
            } else {
                j / POINTS + 1
            };
            (j as f64 * step + 0.1 * i as f64).fract()
        };
        let mut sum = 0.0;
        for (a, re, im) in &terms {
            let (mut size, mut angle) = (1.0, 0.0);
            for (i, n) in a.iter().enumerate() {
                let t = 2.0 * at(i) - 1.0;
                match field.variables[i].kind {
                    Kind::Phase => angle += *n as f64 * t * std::f64::consts::PI,
                    Kind::Growth => size *= (*n as f64 * 4.0 * t).exp(),
                    Kind::Real => size *= (4.0 * t).powi(*n as i32),
                }
            }
            sum += size * (re * angle.cos() - im * angle.sin());
        }
        positive += usize::from(sum > 0.0);
        if (j + 1) % POINTS == 0 {
            changes += positive.min(POINTS - positive);
            positive = 0;
        }
    }
    changes
}
