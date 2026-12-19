//! `Sum.doit` and `Product.doit` for kernel code: the generic `doit`,
//! `Derivative.doit`, the `evalf` of products, `rsolve_hyper`, the
//! factorial rewrites, probability, ... The evaluation itself lives in the
//! summation subsystem (`crate::concrete`, later `bela-concrete`), which
//! registers it here (`docs/design/core-architecture.md`, "Series and
//! concrete prep").

use std::sync::OnceLock;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};

/// `Sum.doit(deep=deep)` of a `Sum` node, or `Product.doit(deep=deep)` of
/// a `Product` node.
pub type DoitFn = fn(&Context, &Expr, bool) -> Result<Expr>;

/// The summation subsystem's evaluation of `Sum` and `Product` nodes.
#[derive(Clone, Copy)]
pub struct ConcreteDoit {
    pub sum: DoitFn,
    pub product: DoitFn,
}

static DOIT: OnceLock<ConcreteDoit> = OnceLock::new();

/// Register the summation subsystem's `Sum.doit` and `Product.doit` (the
/// first registration wins).
pub fn register_doit(doit: ConcreteDoit) {
    let _ = DOIT.set(doit);
}

fn not_installed(what: &str) -> Error {
    crate::ext::required::missing("bela-concrete", what)
}

impl Context {
    /// `Sum.doit(deep=deep)` and `Product.doit(deep=deep)`.
    pub fn limits_doit(&self, e: &Expr, deep: bool) -> Result<Expr> {
        self.check(e)?;
        if let Node::Opaque(class, args) = e.node()
            && let Some(kind) = class.def().limits_kind()
        {
            let native = self.intern(Node::Compound(kind, args.clone()));
            let answer = self.limits_doit(&native, deep)?;
            return Ok(if answer == native { e.clone() } else { answer });
        }
        if let Some(r) = crate::indexed::integration::limits_doit(e, deep)? {
            return Ok(r);
        }
        match e.node() {
            Node::Compound(Compound::Ext(h), _)
                if h.has(crate::ext::flags::SUM)
                    && let Some(r) = crate::ext::family(h.family).limits_doit(self, e, deep) =>
            {
                r
            }
            Node::Compound(Compound::Sum, _) => self.sum_doit(e, deep),
            Node::Compound(Compound::Product, _) => self.product_doit(e, deep),
            Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _) => {
                let hints = crate::integration::IntegralHints {
                    deep,
                    ..Default::default()
                };
                crate::integration::doit(self, e, &hints)
            }
            _ => Err(Error::InvalidArgument("not a Sum or Product".into())),
        }
    }

    /// `Sum.doit(deep=deep)` of the `Sum` `e`, through the registered
    /// summation subsystem.
    pub(crate) fn sum_doit(&self, e: &Expr, deep: bool) -> Result<Expr> {
        match DOIT.get() {
            Some(d) => (d.sum)(self, e, deep),
            None => Err(not_installed("Sum.doit")),
        }
    }

    /// `Product.doit(deep=deep)` of the `Product` `e`, through the
    /// registered summation subsystem.
    pub fn product_doit(&self, e: &Expr, deep: bool) -> Result<Expr> {
        match DOIT.get() {
            Some(d) => (d.product)(self, e, deep),
            None => Err(not_installed("Product.doit")),
        }
    }

    /// `summation(f, (i, a, b))`: `Sum(f, (i, a, b)).doit(deep=False)`.
    pub fn summation1(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Expr> {
        let s = self.sum1(f, i, a, b)?;
        if super::concrete::is_sum(&s) {
            self.limits_doit(&s, false)
        } else {
            Ok(s)
        }
    }
}
