//! The behaviour of the stats classes that kernel operations need, as
//! registered by the stats subsystem (`crate::probability::install`).

use std::sync::OnceLock;

use super::StatsClass;
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// How `_print_RandomDomain` shows a domain.
pub enum DomainForm {
    /// `Domain: <as_boolean()>`
    Boolean(Expr),
    /// `Domain: <symbols> in <set>`
    Set(Expr, Expr),
    /// `Domain on <symbols>`
    Symbols(Expr),
}

/// What the kernel asks of the stats classes. A stats node exists only
/// after the subsystem's constructors ran, which register it.
pub trait StatsRules: Send + Sync + 'static {
    /// `cls(*args)`: the class's constructor.
    fn rebuild(&self, cx: &Context, c: StatsClass, args: Vec<Expr>) -> Result<Expr>;

    /// `n.doit()` of the node `n` of class `c`, rebuilt unevaluated from its
    /// arguments after `doit` (`args`).
    fn doit(&self, cx: &Context, c: StatsClass, n: &Expr, args: Vec<Expr>) -> Result<Expr>;

    /// `e.shape` of a node of a matrix class (`StatsClass::is_matrix`).
    fn matrix_shape(&self, cx: &Context, e: &Expr) -> Result<(Expr, Expr)>;

    /// The form `_print_RandomDomain` prints the domain `d` in.
    fn domain_form(&self, d: &Expr) -> DomainForm;
}

static RULES: OnceLock<&'static dyn StatsRules> = OnceLock::new();

/// Register the stats subsystem's rules (the first registration wins).
pub fn register(rules: &'static dyn StatsRules) {
    let _ = RULES.set(rules);
}

fn rules(what: &str) -> Result<&'static dyn StatsRules> {
    RULES
        .get()
        .copied()
        .ok_or_else(|| Error::Unsupported(format!("{what}: the stats subsystem is not installed")))
}

/// `cls(*args)` of a stats class.
pub fn rebuild(cx: &Context, c: StatsClass, args: Vec<Expr>) -> Result<Expr> {
    rules(c.name())?.rebuild(cx, c, args)
}

/// `n.doit()` of a stats node (see [`StatsRules::doit`]).
pub fn doit(cx: &Context, c: StatsClass, n: &Expr, args: Vec<Expr>) -> Result<Expr> {
    rules(c.name())?.doit(cx, c, n, args)
}

/// `e.shape` of a stats node of a matrix class.
pub fn matrix_shape(e: &Expr) -> Result<(Expr, Expr)> {
    rules("shape")?.matrix_shape(&e.context(), e)
}

/// The form `_print_RandomDomain` prints the domain `d` in.
pub fn domain_form(d: &Expr) -> DomainForm {
    match RULES.get() {
        Some(r) => r.domain_form(d),
        None => DomainForm::Symbols(d.args()[0].clone()),
    }
}
