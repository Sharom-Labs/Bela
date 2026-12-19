//! Integration of `DiracDelta` (`sympy/integrals/deltafunctions.py`):
//! `deltaintegrate` and `change_mul`, with `DiracDelta.is_simple` and its
//! `expand(diracdelta=True, wrt=x)`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::RootsFormulasContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node};
use crate::number::Number;
use crate::order::{args_cnc, sort_key};
use crate::traverse::post_order;

use super::is_integral;
use crate::build::delta_expand::delta_args;

fn is_delta(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::DiracDelta, _))
}

fn has_delta(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_delta)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DeltafunctionsContext {
    /// `DiracDelta.is_simple(x)`: whether the argument is linear in `x`.
    fn delta_is_simple(&self, d: &Expr, x: &Expr) -> Result<bool>;
    /// `change_mul(node, x)`: `(the first simple DiracDelta, the rest of
    /// the product)`, or `(None, the product with its deltas expanded)`.
    fn change_mul(&self, node: &Expr, x: &Expr) -> Result<(Option<Expr>, Option<Expr>)>;
    /// `deltaintegrate(f, x)`: the antiderivative of `f` with `DiracDelta`,
    /// or None.
    fn deltaintegrate(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
}

impl DeltafunctionsContext for crate::Context {
    fn delta_is_simple(&self, d: &Expr, x: &Expr) -> Result<bool> {
        Ok(
            match self.as_poly_opt(&d.args()[0], std::slice::from_ref(x))? {
                Some(p) => self.poly_degree(&p, 0) == Some(1),
                None => false,
            },
        )
    }
    fn change_mul(&self, node: &Expr, x: &Expr) -> Result<(Option<Expr>, Option<Expr>)> {
        let (mut c, nc) = args_cnc(node);
        c.sort_by_cached_key(sort_key);
        let mut sorted = c;
        sorted.extend(nc);
        let mut new_args = vec![];
        let mut dirac: Option<Expr> = None;
        for arg in &sorted {
            let mut arg = arg.clone();
            if let Node::Pow([b, e]) = arg.node()
                && is_delta(b)
            {
                new_args.push(self.pow_(b, &self.sub_(e, &self.one())));
                arg = b.clone();
            }
            if dirac.is_none() && is_delta(&arg) && self.delta_is_simple(&arg, x)? {
                dirac = Some(arg);
            } else {
                new_args.push(arg);
            }
        }
        let Some(dirac) = dirac else {
            let mut new_args = vec![];
            for arg in &sorted {
                if is_delta(arg) {
                    new_args.push(self.expand_diracdelta(arg, x)?);
                } else if let Node::Pow([b, e]) = arg.node()
                    && is_delta(b)
                {
                    new_args.push(self.pow_(&self.expand_diracdelta(b, x)?, e));
                } else {
                    new_args.push(arg.clone());
                }
            }
            let nnode = if new_args != sorted {
                Some(self.expand_(&self.mul_(new_args)))
            } else {
                None
            };
            return Ok((None, nnode));
        };
        Ok((Some(dirac), Some(self.mul_(new_args))))
    }
    fn deltaintegrate(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if !has_delta(f) {
            return Ok(None);
        }
        let kw = super::integral::EvalKw::default_kw(super::Conds::Piecewise);
        if is_delta(f) {
            let h = self.expand_diracdelta(f, x)?;
            if h == *f {
                if self.delta_is_simple(f, x)? {
                    let a = delta_args(f);
                    if a.len() <= 1 {
                        return Ok(Some(
                            self.func_(Func::Heaviside, vec![a[0].clone(), self.half()]),
                        ));
                    }
                    let lc = match self.as_poly_opt(&a[0], &[])? {
                        Some(p) => self.poly_lc(&p),
                        None => return Ok(None),
                    };
                    let k = self.sub_(&a[1], &self.one());
                    let d = if k.is_zero() {
                        self.func_(Func::DiracDelta, vec![a[0].clone()])
                    } else {
                        self.func_(Func::DiracDelta, vec![a[0].clone(), k])
                    };
                    return Ok(Some(self.div_(&d, &lc)));
                }
            } else {
                return self.integrate_kw(&h, x, &kw).map(Some);
            }
        } else if matches!(f.node(), Node::Mul(_) | Node::Pow(_)) {
            let g = self.expand_(f);
            if *f != g {
                let fh = self.integrate_kw(&g, x, &kw)?;
                if !is_integral(&fh) {
                    return Ok(Some(fh));
                }
            } else {
                let (deltaterm, rest_mult) = self.change_mul(f, x)?;
                match deltaterm {
                    None => {
                        if let Some(r) = rest_mult
                            && crate::truthy(&r)
                        {
                            return self.integrate_kw(&r, x, &kw).map(Some);
                        }
                    }
                    Some(dt) => {
                        let mut rest = rest_mult.expect("the rest of the product");
                        let mut dt = self.expand_diracdelta(&dt, x)?;
                        if let Node::Mul(_) = dt.node() {
                            let (d2, r2) = self.change_mul(&dt, x)?;
                            dt = d2.expect("a simple delta");
                            rest = self.mul_(vec![rest, r2.expect("the rest")]);
                        }
                        // `deltaterm.args[0]`: the expansion can leave an atom
                        // (`DiracDelta(-oo*x)` expands to `nan`).
                        if dt.args().is_empty() {
                            return Err(Error::Index("tuple index out of range".into()));
                        }
                        let a = delta_args(&dt);
                        // `solve(arg, x)[0]` for the linear argument.
                        let p = self
                            .as_poly_opt(&a[0], std::slice::from_ref(x))?
                            .expect("a linear argument");
                        let point = self.roots_linear(&p)?.remove(0);
                        let mut n: i64 = match a.get(1).and_then(|k| k.as_number()) {
                            Some(Number::Integer(i)) => i.to_i64().unwrap_or(0),
                            _ => 0,
                        };
                        let mut m: i64 = 0;
                        while n >= 0 {
                            let dn = self.delta_diff_n(&rest, x, n as usize)?;
                            let sign = self.pow_(&self.int(-1), &self.int(n));
                            let r = self.mul_(vec![sign, self.subs_(&dn, x, &point)?]);
                            if facts(&r).zero() == Some(true) {
                                n -= 1;
                                m += 1;
                            } else if m == 0 {
                                let hv = self.func_(
                                    Func::Heaviside,
                                    vec![self.sub_(x, &point), self.half()],
                                );
                                return Ok(Some(self.mul_(vec![r, hv])));
                            } else {
                                let dd = if m == 1 {
                                    self.func_(Func::DiracDelta, vec![x.clone()])
                                } else {
                                    self.func_(Func::DiracDelta, vec![x.clone(), self.int(m - 1)])
                                };
                                return Ok(Some(self.mul_(vec![r, dd])));
                            }
                        }
                        return Ok(Some(self.zero()));
                    }
                }
            }
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DeltafunctionsContextInternal {
    /// `e.expand(diracdelta=True, wrt=x)`.
    fn expand_diracdelta(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    /// `e.diff(x, n)`.
    fn delta_diff_n(&self, e: &Expr, x: &Expr, n: usize) -> Result<Expr>;
}

impl DeltafunctionsContextInternal for crate::Context {
    fn expand_diracdelta(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let mut map = crate::hash::ExprMap::default();
        for n in post_order(std::slice::from_ref(e)) {
            if is_delta(&n) {
                let r = self.delta_expand_rule(&n, x)?;
                if r != n {
                    map.insert(n, r);
                }
            }
        }
        let e = if map.is_empty() {
            e.clone()
        } else {
            self.xreplace_one(e, &map)
        };
        Ok(self.expand_(&e))
    }
    fn delta_diff_n(&self, e: &Expr, x: &Expr, n: usize) -> Result<Expr> {
        let mut e = e.clone();
        for _ in 0..n {
            e = self.diff1(&e, x)?;
        }
        Ok(e)
    }
}
