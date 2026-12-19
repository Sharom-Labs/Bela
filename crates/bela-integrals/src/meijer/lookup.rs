//! Function-to-G rules from SymPy 1.14 meijerint.py, Prudnikov §8.4.
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::super::has;
use super::rewrite::{monomial, polar_coefficient, rational, strip_polar_zero};
use super::*;
use crate::assume::facts;
#[allow(unused_imports)]
use crate::prelude::*;

/// Entries kept in the `_rewrite_single` memo before it is cleared
/// (SymPy's default `cacheit` size).
const REWRITE_SINGLE_LIMIT: usize = 1000;

type RewriteSingleMemo = std::collections::HashMap<(Expr, Expr, bool), Option<Rewrite>>;

thread_local! {
    /// `_rewrite_single(f, x, recursive)` results.
    static REWRITE_SINGLE: std::cell::RefCell<RewriteSingleMemo> =
        std::cell::RefCell::new(RewriteSingleMemo::new());
}

/// Empty the `_rewrite_single` memo (part of `clear_cache`).
pub(crate) fn clear_memo() {
    let m = REWRITE_SINGLE.with_borrow_mut(std::mem::take);
    drop(m);
}

/// Construct the native formula collection in the low-level upstream layout.
/// The same rewrite implementation instantiates each generic symbolic rule;
/// no Python algorithm/table generation or runtime reference dependency.

/// Prudnikov §8.4.2 truncated powers: the finite-bound reduction is a
/// genuine G rewrite, so it shares the Mellin/convolution kernels.
fn truncated_power(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Rewrite>> {
    let args = c.make_mul_args(f);
    if args.len() != 2 {
        return Ok(None);
    }
    for (i, h) in args.iter().enumerate() {
        let Node::Func(Func::Heaviside, hh) = h.node() else {
            continue;
        };
        // `(b - t)**(a - 1)` matches a factor that is not a power with
        // `a - 1 = 1`: `(1 - x)*Heaviside(1 - x)`.
        let one = c.one();
        let (base, exponent) = match args[1 - i].node() {
            Node::Pow([base, exponent]) => (base, exponent),
            Node::Add(_) => (&args[1 - i], &one),
            _ => continue,
        };
        if has(exponent, x) {
            continue;
        }
        let (constant, variable) = c.as_independent(base, std::slice::from_ref(x), Some(true));
        let Some((a, q)) = monomial(c, &variable, x) else {
            continue;
        };
        if q.is_zero() {
            continue;
        }
        let cutoff = facts(&a).negative() == Some(true);
        let bound = if cutoff {
            constant.clone()
        } else {
            c.neg_(&constant)
        };
        let scale = if cutoff { c.neg_(&a) } else { a };
        if facts(&bound).nonpositive() == Some(true) {
            continue;
        }
        if hh[0] != *base {
            if !rational(&q)
                || facts(&q).positive() != Some(true)
                || facts(&scale).positive() != Some(true)
            {
                continue;
            }
            let root = c.pow_(&c.div_(&bound, &scale), &c.div_(&c.one(), &q));
            let expected = if cutoff {
                c.sub_(&root, x)
            } else {
                c.sub_(x, &root)
            };
            if hh[0] != expected {
                continue;
            }
        }
        let parameter = c.add_(vec![exponent.clone(), c.one()]);
        let gamma = c.func_(Func::Gamma, vec![parameter.clone()]);
        if matches!(gamma.node(), Node::Special(Special::ComplexInfinity)) {
            continue;
        }
        let g = G {
            an: if cutoff {
                vec![]
            } else {
                vec![parameter.clone()]
            },
            ap: if cutoff { vec![parameter] } else { vec![] },
            bm: if cutoff { vec![c.zero()] } else { vec![] },
            bq: if cutoff { vec![] } else { vec![c.zero()] },
            argument: c.div_(&c.mul_(vec![scale, c.pow_(x, &q)]), &bound),
        };
        let coefficient = c.mul_(vec![gamma, c.pow_(&bound, exponent)]);
        let condition = super::conditions::lt(c, &c.zero(), &bound)?;
        return Ok(Some(Rewrite {
            condition_is_literal: false,
            terms: vec![Term {
                coefficient_is_literal: false,
                exponent_is_literal: false,
                coefficient,
                exponent: c.zero(),
                g,
            }],
            condition,
        }));
    }
    Ok(None)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerLookupContext {
    /// `_rewrite_single(f,x,recursive)`. Recursive Mellin inversion is not
    /// silently substituted by an unrelated integration algorithm.
    fn meijer_rewrite_single(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite>>;
    fn meijer_rewrite_single_mode(
        &self,
        f: &Expr,
        x: &Expr,
        recursive: bool,
    ) -> Result<Option<Rewrite>>;
    fn meijer_lookup(&self, z: &Expr) -> Result<Vec<LookupEntry>>;
}

impl MeijerLookupContext for crate::Context {
    fn meijer_rewrite_single(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite>> {
        self.meijer_rewrite_single_mode(f, x, true)
    }
    fn meijer_rewrite_single_mode(
        &self,
        f: &Expr,
        x: &Expr,
        recursive: bool,
    ) -> Result<Option<Rewrite>> {
        self.check(f)?;
        self.check(x)?;
        // `_rewrite_single` is `cacheit`: the same rewrite (with the same
        // dummies) is returned for the same arguments.
        crate::install();
        let key = (f.clone(), x.clone(), recursive);
        if let Some(hit) = REWRITE_SINGLE.with_borrow(|m| m.get(&key).cloned()) {
            return Ok(hit);
        }
        let stamp = bela_core::build::func::eval_stamp();
        // cacheit's `except TypeError` inspects `args[0].startswith`.
        let r = self
            .meijer_rewrite_single_uncached(f, x, recursive)
            .map_err(crate::Error::through_cacheit)?;
        if stamp.is_none() || bela_core::build::func::eval_stamp() != stamp {
            // Cut short (an interrupt, a budget, a limit): not kept.
            return Ok(r);
        }
        REWRITE_SINGLE.with_borrow_mut(|m| {
            if m.len() >= REWRITE_SINGLE_LIMIT {
                m.clear();
            }
            m.insert(key, r.clone());
        });
        Ok(r)
    }
    fn meijer_lookup(&self, z: &Expr) -> Result<Vec<LookupEntry>> {
        let wild = |name| self.wild(name, &[], vec![z.clone()], vec![]);
        let p = wild("p")?;
        let q = wild("q")?;
        let a = wild("a")?;
        let b = wild("b")?;
        let t = self.mul_(vec![p, self.pow_(z, &q)]);
        let mut formulas = vec![
            a.clone(),
            self.pow_(&self.add_(vec![b, t.clone()]), &self.neg_(&a)),
        ];
        let unary = [
            Func::Sin,
            Func::Cos,
            Func::Sinc,
            Func::Sinh,
            Func::Cosh,
            Func::Erf,
            Func::Erfc,
            Func::Erfi,
            Func::Si,
            Func::Ci,
            Func::Shi,
            Func::Chi,
            Func::Fresnels,
            Func::Fresnelc,
            Func::EllipticK,
            Func::EllipticE,
        ];
        formulas.push(self.func_(Func::Exp, vec![self.neg_(&t)]));
        for fun in unary {
            formulas.push(self.func_(fun, vec![t.clone()]));
        }
        for fun in [
            Func::Besselj,
            Func::Bessely,
            Func::Besseli,
            Func::Besselk,
            Func::Expint,
        ] {
            formulas.push(self.func_(fun, vec![a.clone(), t.clone()]));
        }
        let mut out = vec![];
        for formula in formulas {
            if let Some(r) = self.meijer_rewrite_single(&formula, z)? {
                let types = if let Node::Func(fun, _) = formula.node() {
                    vec![fun.name().to_string()]
                } else {
                    vec![]
                };
                let terms = r
                    .terms
                    .into_iter()
                    .map(|t| {
                        Ok((
                            self.mul_(vec![t.coefficient, self.pow_(z, &t.exponent)]),
                            t.g.expr(self)?,
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?;
                out.push((types, formula, terms, r.condition, r.condition_is_literal));
            }
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerLookupContextInternal {
    fn meijer_rewrite_single_uncached(
        &self,
        f: &Expr,
        x: &Expr,
        recursive: bool,
    ) -> Result<Option<Rewrite>>;
    /// A matched Wild's value as `_rewrite_single` substitutes it:
    /// `unpolarify(polarify(to, lift=True), exponents_only=True)`.
    fn lookup_parameter(&self, to: &Expr) -> Result<Expr>;
    fn native_rewrite_single(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite>>;
}

impl MeijerLookupContextInternal for crate::Context {
    fn meijer_rewrite_single_uncached(
        &self,
        f: &Expr,
        x: &Expr,
        recursive: bool,
    ) -> Result<Option<Rewrite>> {
        if let Some(r) = self.native_rewrite_single(f, x)? {
            return Ok(Some(r));
        }
        // SymPy's table, for the formulas the native rules don't have
        if G::from_expr(f).is_none() && has(f, x) {
            if let Some(r) = self.sympy_table_rewrite(f, x)? {
                return Ok(Some(r));
            }
        }
        // try recursive mellin transform
        if !recursive || G::from_expr(f).is_some() {
            return Ok(None);
        }
        self.meijer_recursive_mellin(f, x)
    }
    fn lookup_parameter(&self, to: &Expr) -> Result<Expr> {
        Ok(self.unpolarify_with(&self.polarify(to, true)?, true))
    }
    fn native_rewrite_single(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite>> {
        if let Some(mut g) = G::from_expr(f) {
            let Some((a, b)) = monomial(self, &g.argument, x) else {
                return Ok(None);
            };
            if !rational(&b) || b.is_zero() {
                return Ok(None);
            }
            g.argument = self.mul_(vec![a, self.pow_(x, &b)]);
            return Ok(Some(Rewrite {
                condition_is_literal: true,
                terms: vec![Term {
                    coefficient_is_literal: true,
                    exponent_is_literal: true,
                    coefficient: self.one(),
                    exponent: self.zero(),
                    g,
                }],
                condition: truth(self),
            }));
        }
        let pi = self.special(Special::Pi);
        let half = self.mj_rat(1, 2);
        let sqrtpi = self.pow_(&pi, &half);
        let mut g = G {
            an: vec![],
            ap: vec![],
            bm: vec![],
            bq: vec![],
            argument: x.clone(),
        };
        let mut coefficient = self.one();
        let mut exponent = self.zero();
        if !has(f, x) {
            let mut g2 = g.clone();
            g.an = vec![self.one()];
            g.bq = vec![self.zero()];
            g2.ap = vec![self.one()];
            g2.bm = vec![self.zero()];
            return Ok(Some(Rewrite {
                condition_is_literal: true,
                terms: vec![
                    Term {
                        coefficient_is_literal: false,
                        exponent_is_literal: false,
                        coefficient: f.clone(),
                        exponent: self.zero(),
                        g,
                    },
                    Term {
                        coefficient_is_literal: false,
                        exponent_is_literal: false,
                        coefficient: f.clone(),
                        exponent: self.zero(),
                        g: g2,
                    },
                ],
                condition: truth(self),
            }));
        }
        // Affine powers use the shared source table below: its lifted
        // substitutions preserve coefficients on the logarithmic surface.
        if let Some(r) = truncated_power(self, f, x)? {
            return Ok(Some(r));
        }
        let Node::Func(fun, args) = f.node() else {
            return Ok(None);
        };
        // Heaviside's conditional rewrites require the table's lifted
        // substitutions too; a plain signed scale discards the contour sheet.
        if *fun == Func::Heaviside {
            return Ok(None);
        }
        let arg = args.last().unwrap();
        // The table's argument pattern `t = p*z**q` (Wilds excluding z),
        // matched as SymPy's matcher does: a coefficient that `Mul.matches`
        // doesn't split off (2*(EulerGamma - pi)/3) has no formula.
        let pw = self.wild("p", &[], vec![x.clone()], vec![])?;
        let qw = self.wild("q", &[], vec![x.clone()], vec![])?;
        let pattern = self.mul_(vec![pw.clone(), self.pow_(x, &qw)]);
        let Some(m) = self.pattern_match(arg, &pattern, true)? else {
            return Ok(None);
        };
        let get = |w: &Expr| m.0.iter().find(|(k, _)| k == w).map(|(_, v)| v.clone());
        let (Some(p), Some(q)) = (get(&pw), get(&qw)) else {
            return Ok(None);
        };
        if q.is_zero() {
            return Ok(None);
        }
        let t = self.mul_(vec![polar_coefficient(self, &p)?, self.pow_(x, &q)]);
        let t2 = self.pow_(&t, &self.int(2));
        g.argument = self.div_(&t2, &self.int(4));
        use Func as F;
        match *fun {
            F::Exp => {
                g.bm = vec![self.zero()];
                // `exp(polar_lift(-1)*t)` matches `t = p*z**q/exp_polar(I*pi)`.
                let minus_i_pi = self.mul_(vec![
                    self.int(-1),
                    self.special(Special::ImaginaryUnit),
                    self.special(Special::Pi),
                ]);
                let t = self.mul_(vec![p.clone(), self.exp_polar_(&minus_i_pi)]);
                g.argument = self.mul_(vec![polar_coefficient(self, &t)?, self.pow_(x, &q)]);
            }
            F::Sin => {
                g.bm = vec![half.clone()];
                g.bq = vec![self.zero()];
                coefficient = sqrtpi;
            }
            F::Cos => {
                g.bm = vec![self.zero()];
                g.bq = vec![half.clone()];
                coefficient = sqrtpi;
            }
            F::Sinc => {
                g.bm = vec![self.zero()];
                g.bq = vec![self.neg_(&half)];
                coefficient = self.div_(&sqrtpi, &self.int(2));
            }
            F::Sinh => {
                g.ap = vec![self.one()];
                g.bm = vec![half.clone()];
                g.bq = vec![self.one(), self.zero()];
                coefficient = self.pow_(&pi, &self.mj_rat(3, 2));
            }
            F::Cosh => {
                g.ap = vec![half.clone()];
                g.bm = vec![self.zero()];
                g.bq = vec![half.clone(), half.clone()];
                coefficient = self.pow_(&pi, &self.mj_rat(3, 2));
            }
            F::Erf => {
                g.an = vec![self.one()];
                g.bm = vec![half.clone()];
                g.bq = vec![self.zero()];
                g.argument = t2;
                coefficient = self.div_(&self.one(), &sqrtpi);
            }
            F::Erfc => {
                g.ap = vec![self.one()];
                g.bm = vec![self.zero(), half.clone()];
                g.argument = t2;
                coefficient = self.div_(&self.one(), &sqrtpi);
            }
            F::Erfi => {
                g.an = vec![half.clone()];
                g.bm = vec![self.zero()];
                g.bq = vec![self.neg_(&half)];
                g.argument = self.neg_(&t2);
                coefficient = self.div_(&p, &sqrtpi);
                exponent = q;
            }
            F::Si => {
                g.an = vec![self.one()];
                g.bm = vec![half.clone()];
                g.bq = vec![self.zero(), self.zero()];
                coefficient = self.div_(&sqrtpi, &self.int(2));
            }
            F::Ci => {
                g.ap = vec![self.one()];
                g.bm = vec![self.zero(), self.zero()];
                g.bq = vec![half.clone()];
                coefficient = self.div_(&self.neg_(&sqrtpi), &self.int(2));
            }
            F::Shi => {
                g.an = vec![half.clone()];
                g.bm = vec![self.zero()];
                g.bq = vec![self.neg_(&half), self.neg_(&half)];
                g.argument = self.neg_(&g.argument);
                coefficient = self.div_(&self.mul_(vec![p, sqrtpi]), &self.int(4));
                exponent = q;
            }
            F::Chi => {
                g.ap = vec![half.clone(), self.one()];
                g.bm = vec![self.zero(), self.zero()];
                g.bq = vec![half.clone(), half.clone()];
                coefficient = self.div_(
                    &self.neg_(&self.pow_(&pi, &self.mj_rat(3, 2))),
                    &self.int(2),
                );
            }
            F::Expint if !has(&args[0], x) => {
                let a = &self.lookup_parameter(&args[0])?;
                g.ap = vec![a.clone()];
                g.bm = vec![self.sub_(a, &self.one()), self.zero()];
                g.argument = t;
            }
            F::Fresnels | F::Fresnelc => {
                g.an = vec![self.one()];
                let a = if *fun == F::Fresnels {
                    self.mj_rat(3, 4)
                } else {
                    self.mj_rat(1, 4)
                };
                g.bm = vec![a.clone()];
                g.bq = vec![self.zero(), self.sub_(&self.one(), &a)];
                g.argument = self.div_(
                    &self.mul_(vec![
                        self.pow_(&pi, &self.int(2)),
                        self.pow_(&t, &self.int(4)),
                    ]),
                    &self.int(16),
                );
                coefficient = half.clone();
            }
            F::Besselj | F::Bessely | F::Besseli | F::Besselk if !has(&args[0], x) => {
                let a = self.div_(&self.lookup_parameter(&args[0])?, &self.int(2));
                let minus = self.neg_(&a);
                match *fun {
                    F::Besselj => {
                        g.bm = vec![a];
                        g.bq = vec![minus];
                    }
                    F::Bessely => {
                        let b = self.neg_(&self.add_(vec![a.clone(), half.clone()]));
                        g.ap = vec![b.clone()];
                        g.bm = vec![a, minus];
                        g.bq = vec![b];
                    }
                    F::Besseli => {
                        let b = self.add_(vec![a.clone(), half.clone()]);
                        g.ap = vec![b.clone()];
                        g.bm = vec![a];
                        g.bq = vec![minus, b];
                        coefficient = pi;
                    }
                    _ => {
                        g.bm = vec![a, minus];
                        coefficient = half;
                    }
                }
            }
            F::EllipticK | F::EllipticE => {
                g.an = vec![
                    half.clone(),
                    if *fun == F::EllipticK {
                        half.clone()
                    } else {
                        self.mj_rat(3, 2)
                    },
                ];
                g.bm = vec![self.zero()];
                g.bq = vec![self.zero()];
                g.argument = self.neg_(&t);
                coefficient = if *fun == F::EllipticK {
                    half
                } else {
                    self.mj_rat(-1, 4)
                };
            }
            _ => return Ok(None),
        }
        // The polar lift preserves the continuation of arbitrary complex p.
        g.argument = strip_polar_zero(self, &g.argument);
        if let Some((a, b)) = monomial(self, &g.argument, x) {
            g.argument = self.mul_(vec![a, self.pow_(x, &b)]);
        }
        // `if Tuple(*(r1 + (g,))).has(oo, zoo, -oo): continue`: the
        // formula's only term is dropped, and the table moves on.
        let infinite = |e: &Expr| {
            super::super::has_node(e, |n| {
                matches!(
                    n.node(),
                    Node::Special(
                        Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
                    )
                )
            })
        };
        if g.an
            .iter()
            .chain(&g.ap)
            .chain(&g.bm)
            .chain(&g.bq)
            .chain([&g.argument, &coefficient, &exponent])
            .any(infinite)
        {
            return Ok(None);
        }
        Ok(Some(Rewrite {
            condition_is_literal: true,
            terms: vec![Term {
                coefficient_is_literal: false,
                exponent_is_literal: false,
                coefficient,
                exponent,
                g,
            }],
            condition: truth(self),
        }))
    }
}
