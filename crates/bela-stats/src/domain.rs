//! Random domains (`RandomDomain` and its subclasses in `rv.py`,
//! `crv.py`, `drv.py` and `frv.py`): their symbols, sets and boolean
//! forms, the integrals of continuous domains and the elements of finite
//! ones.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::InequalitiesContext as _;
use bela_sets::prelude::PropsContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::{StatsClass, class_of, not_implemented, value_error};
use crate::build::inequality_types::RatItem;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};

use StatsClass as C;

/// An element of a finite domain: SymPy's `frozenset` of `(symbol,
/// value)` pairs, in the order SymPy builds it.
pub(crate) type FiniteElem = Vec<(Expr, Expr)>;

fn class(d: &Expr) -> Result<StatsClass> {
    class_of(d).ok_or_else(|| Error::Type(format!("{d} is not a random domain")))
}

fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DomainContext {
    /// `domain.symbols`, the items of the FiniteSet.
    fn domain_symbols(&self, d: &Expr) -> Result<Vec<Expr>>;
    /// `domain.domains` of a product domain.
    fn domain_domains(&self, d: &Expr) -> Vec<Expr>;
    /// `domain.set`.
    fn domain_set(&self, d: &Expr) -> Result<Expr>;
    /// `domain.as_boolean()`.
    fn domain_as_boolean(&self, d: &Expr) -> Result<Expr>;
    /// The elements of a finite domain, in the order SymPy iterates it.
    fn finite_domain_elements(&self, d: &Expr) -> Result<Vec<FiniteElem>>;
    /// `ConditionalFiniteDomain._test(elem)`.
    fn finite_domain_test(&self, d: &Expr, elem: &[(Expr, Expr)]) -> Result<bool>;
    /// `domain.compute_expectation(expr, variables)` of a continuous
    /// domain: the integral of `expr` over it.
    fn domain_compute_expectation(
        &self,
        d: &Expr,
        expr: &Expr,
        variables: Option<&[Expr]>,
    ) -> Result<Expr>;
    /// `reduce_rational_inequalities_wrap(condition, var)`: the set where
    /// the condition holds.
    fn reduce_rational_inequalities_wrap(&self, cond: &Expr, var: &Expr) -> Result<Expr>;
}

impl DomainContext for crate::Context {
    fn domain_symbols(&self, d: &Expr) -> Result<Vec<Expr>> {
        Ok(match class(d)? {
            C::SingleDomain
            | C::SingleContinuousDomain
            | C::SingleDiscreteDomain
            | C::SingleFiniteDomain
            | C::MatrixDomain => vec![d.args()[0].clone()],
            c if c.is_conditional_domain() => self.domain_symbols(&d.args()[0])?,
            c if c.is_product_domain() => {
                let mut all = vec![];
                for sub in self.domain_domains(d) {
                    all.extend(self.domain_symbols(&sub)?);
                }
                self.finite_set(all, true)?.args().to_vec()
            }
            _ => d.args()[0].args().to_vec(),
        })
    }
    fn domain_domains(&self, d: &Expr) -> Vec<Expr> {
        if class_of(d) == Some(C::ConditionalFiniteDomain) {
            return self.domain_domains(&d.args()[0]);
        }
        d.args().to_vec()
    }
    fn domain_set(&self, d: &Expr) -> Result<Expr> {
        match class(d)? {
            C::ProductDomain
            | C::ProductContinuousDomain
            | C::ProductDiscreteDomain
            | C::ProductFiniteDomain => {
                let sets = self
                    .domain_domains(d)
                    .iter()
                    .map(|s| self.domain_set(s))
                    .collect::<Result<Vec<_>>>()?;
                self.product_set(sets)
            }
            C::ConditionalDomain => {
                Err(not_implemented("Set of Conditional Domain not Implemented"))
            }
            C::ConditionalContinuousDomain => {
                let syms = self.domain_symbols(d)?;
                if syms.len() != 1 {
                    return Err(not_implemented("Set of Conditional Domain not Implemented"));
                }
                let full = self.domain_set(&d.args()[0])?;
                let red = self.reduce_rational_inequalities_wrap(&d.args()[1], &syms[0])?;
                self.set_intersection(vec![full, red], true)
            }
            C::ConditionalDiscreteDomain => {
                let syms = self.domain_symbols(d)?;
                if syms.len() > 1 {
                    return Err(not_implemented(
                        "Multivariate conditional domains are not yet implemented.",
                    ));
                }
                let red = self.reduce_rational_inequalities_wrap(&d.args()[1], &syms[0])?;
                let full = self.domain_set(&d.args()[0])?;
                self.set_intersection(vec![red, full], true)
            }
            C::ConditionalFiniteDomain => {
                let full = &d.args()[0];
                if class(full)? != C::SingleFiniteDomain {
                    return Err(not_implemented(
                        "Not implemented on multi-dimensional conditional domain",
                    ));
                }
                let sym = &full.args()[0];
                let mut keep = vec![];
                for elem in self.set_elements(&full.args()[1])? {
                    if self.finite_domain_test(d, &[(sym.clone(), elem.clone())])? {
                        keep.push(elem);
                    }
                }
                self.finite_set(keep, true)
            }
            _ => d
                .args()
                .get(1)
                .cloned()
                .ok_or_else(|| Error::Index("tuple index out of range".into())),
        }
    }
    fn domain_as_boolean(&self, d: &Expr) -> Result<Expr> {
        match class(d)? {
            C::SingleContinuousDomain => self.set_as_relational(&d.args()[1], &d.args()[0]),
            C::SingleDiscreteDomain => self.contains_new(&d.args()[0], &d.args()[1], true),
            C::ContinuousDomain => Err(not_implemented("Not Implemented for generic Domains")),
            C::ProductDiscreteDomain => Err(Error::Type(
                "SympifyError: the domains' as_boolean methods".into(),
            )),
            C::ConditionalDomain
            | C::ConditionalContinuousDomain
            | C::ConditionalDiscreteDomain => {
                let full = self.domain_as_boolean(&d.args()[0])?;
                self.and_or(true, vec![full, d.args()[1].clone()])
            }
            C::ProductDomain | C::ProductContinuousDomain => {
                let parts = self
                    .domain_domains(d)
                    .iter()
                    .map(|s| self.domain_as_boolean(s))
                    .collect::<Result<Vec<_>>>()?;
                self.and_or(true, parts)
            }
            C::FiniteDomain
            | C::SingleFiniteDomain
            | C::ProductFiniteDomain
            | C::ConditionalFiniteDomain => {
                let mut ors = vec![];
                for elem in self.finite_domain_elements(d)? {
                    let mut ands = vec![];
                    for (s, v) in elem {
                        ands.push(self.relational(Compound::Equality, &s, &v)?);
                    }
                    ors.push(self.and_or(true, ands)?);
                }
                self.and_or(false, ors)
            }
            c => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_boolean'",
                c.name()
            ))),
        }
    }
    fn finite_domain_elements(&self, d: &Expr) -> Result<Vec<FiniteElem>> {
        match class(d)? {
            C::SingleFiniteDomain => {
                let sym = &d.args()[0];
                Ok(self
                    .set_elements(&d.args()[1])?
                    .into_iter()
                    .map(|v| vec![(sym.clone(), v)])
                    .collect())
            }
            C::ProductFiniteDomain => {
                let mut acc: Vec<FiniteElem> = vec![vec![]];
                for sub in self.domain_domains(d) {
                    let elems = self.finite_domain_elements(&sub)?;
                    let mut next = vec![];
                    for a in &acc {
                        for e in &elems {
                            let mut x = a.clone();
                            for p in e {
                                if !x.contains(p) {
                                    x.push(p.clone());
                                }
                            }
                            next.push(x);
                        }
                    }
                    acc = next;
                }
                Ok(acc)
            }
            C::ConditionalFiniteDomain => {
                let mut out = vec![];
                for e in self.finite_domain_elements(&d.args()[0])? {
                    if self.finite_domain_test(d, &e)? {
                        out.push(e);
                    }
                }
                Ok(out)
            }
            _ => {
                // FiniteDomain(elements): FiniteSets of (symbol, value)
                // tuples.
                // `for sym, val in item`: Python unpacking of each entry.
                let mut out = vec![];
                for el in d.args()[0].args() {
                    let mut item = vec![];
                    for t in crate::order::sympy_args(el) {
                        let tuple = matches!(t.node(), Node::Compound(Compound::Tuple, _));
                        match t.args() {
                            [s, v] if tuple => item.push((s.clone(), v.clone())),
                            a if tuple && a.len() < 2 => {
                                return Err(value_error(format!(
                                    "not enough values to unpack (expected 2, got {})",
                                    a.len()
                                )));
                            }
                            _ if tuple => {
                                return Err(value_error("too many values to unpack (expected 2)"));
                            }
                            _ => {
                                return Err(crate::Error::Type(format!(
                                    "cannot unpack non-iterable {} object",
                                    crate::order::class_name(&t)
                                )));
                            }
                        }
                    }
                    out.push(item);
                }
                Ok(out)
            }
        }
    }
    fn finite_domain_test(&self, d: &Expr, elem: &[(Expr, Expr)]) -> Result<bool> {
        let val = self.xreplace_map(&d.args()[1], elem)?;
        if is_true(&val) {
            return Ok(true);
        }
        if is_false(&val) {
            return Ok(false);
        }
        if let Node::Compound(Compound::Equality, a) = val.node() {
            return Ok(a[0] == a[1]);
        }
        Err(value_error(format!(
            "Undecidable if {}",
            crate::display::to_str(&val)
        )))
    }
    fn domain_compute_expectation(
        &self,
        d: &Expr,
        expr: &Expr,
        variables: Option<&[Expr]>,
    ) -> Result<Expr> {
        let symbols = self.domain_symbols(d)?;
        let variables = variables.map_or_else(|| symbols.clone(), <[Expr]>::to_vec);
        match class(d)? {
            C::SingleContinuousDomain => {
                if variables.is_empty() {
                    return Ok(expr.clone());
                }
                let same = variables.iter().all(|v| symbols.contains(v))
                    && symbols.iter().all(|s| variables.contains(s));
                if !same {
                    return Err(value_error("Values should be equal"));
                }
                let lim = self.interval_limit(&d.args()[0], &d.args()[1])?;
                self.limits_new(Compound::Integral, expr, &[lim], 1)
            }
            C::ProductContinuousDomain => {
                let mut expr = expr.clone();
                for sub in self.domain_domains(d) {
                    let subsyms = self.domain_symbols(&sub)?;
                    let vars: Vec<Expr> = variables
                        .iter()
                        .filter(|v| subsyms.contains(v))
                        .cloned()
                        .collect();
                    if !vars.is_empty() {
                        expr = self.domain_compute_expectation(&sub, &expr, Some(&vars))?;
                    }
                }
                Ok(expr)
            }
            C::ConditionalContinuousDomain => {
                if variables.is_empty() {
                    return Ok(expr.clone());
                }
                let full = self.domain_compute_expectation(&d.args()[0], expr, Some(&variables))?;
                let mut integrand = full.args()[0].clone();
                let mut limits: Vec<Expr> = full.args()[1..].to_vec();
                let mut conditions = vec![d.args()[1].clone()];
                while let Some(cond) = conditions.pop() {
                    match cond.node() {
                        Node::Compound(Compound::And, a) => conditions.extend(a.iter().cloned()),
                        Node::Compound(Compound::Or, _) => {
                            return Err(not_implemented("Or not implemented here"));
                        }
                        Node::Compound(Compound::Equality, a) => {
                            let delta = self
                                .func(crate::expr::Func::DiracDelta, &[self.sub(&a[0], &a[1])?])?;
                            integrand = self.mul([integrand, delta])?;
                        }
                        Node::Compound(k, _) if k.is_relational() => {
                            let fs = self.free_symbols(&cond);
                            let syms: Vec<&Expr> =
                                symbols.iter().filter(|s| fs.contains(*s)).collect();
                            if syms.len() != 1 {
                                return Err(not_implemented(
                                    "Multivariate Inequalities not yet implemented",
                                ));
                            }
                            let symbol = syms[0];
                            for lim in limits.iter_mut() {
                                if lim.args()[0] == *symbol {
                                    let cintvl =
                                        self.reduce_rational_inequalities_wrap(&cond, symbol)?;
                                    let lintvl = self.interval(
                                        &lim.args()[1],
                                        &lim.args()[2],
                                        false,
                                        false,
                                    )?;
                                    let intvl =
                                        self.set_intersection(vec![cintvl, lintvl], true)?;
                                    let (l, r) = self.interval_ends(&intvl)?;
                                    *lim = self.tuple_(vec![symbol.clone(), l, r]);
                                }
                            }
                        }
                        Node::Compound(k, _) if k.is_boolean() => {}
                        Node::Special(Special::True | Special::False) => {}
                        _ => {
                            return Err(Error::Type(format!(
                                "Condition {} is not a relational or Boolean",
                                crate::display::to_str(&cond)
                            )));
                        }
                    }
                }
                self.limits_new(Compound::Integral, &integrand, &limits, 1)
            }
            c => Err(not_implemented(format!(
                "compute_expectation of {}",
                c.name()
            ))),
        }
    }
    fn reduce_rational_inequalities_wrap(&self, cond: &Expr, var: &Expr) -> Result<Expr> {
        // A random symbol is an opaque generator: reduce in a dummy with its
        // facts, so that its space (which may hold large densities) is left
        // alone; the result is a set, free of the generator.
        if super::is_random_symbol(var) {
            use crate::assume::{Fact, ask};
            let given: Vec<(Fact, bool)> =
                [Fact::Real, Fact::Integer, Fact::Positive, Fact::Finite]
                    .into_iter()
                    .filter_map(|f| ask(var, f).map(|v| (f, v)))
                    .collect();
            let name = match super::rv_symbol(var).node() {
                Node::Symbol(s) => s.name().to_string(),
                _ => "x".into(),
            };
            let d = self.dummy(Some(&name), &given, None)?;
            let cond = self.xreplace_map(cond, &[(var.clone(), d.clone())])?;
            return self
                .reduce_rational_inequalities_wrap(&cond, &d)
                .map_err(|e| match e {
                    // The message shows the random symbol, not the dummy.
                    Error::InvalidArgument(m) => {
                        Error::InvalidArgument(m.replace(&format!("_{name}"), &name))
                    }
                    e => e,
                });
        }
        let one = |c: &Expr| -> Result<Expr> {
            self.reduce_rational_inequalities(&[vec![RatItem::Expr(c.clone())]], var, false)
                .map_err(|e| match e {
                    Error::Polynomial(_) => value_error(format!(
                        "Reduction of condition failed [{}]\n",
                        crate::display::to_str(c)
                    )),
                    e => e,
                })
        };
        match cond.node() {
            Node::Compound(k, _) if k.is_relational() => one(cond),
            Node::Compound(Compound::Or, a) => {
                let sets = a.iter().map(one).collect::<Result<Vec<_>>>()?;
                self.set_union(sets, true)
            }
            Node::Compound(Compound::And, a) => {
                let sets = a.iter().map(one).collect::<Result<Vec<_>>>()?;
                let mut i = sets[0].clone();
                for s in &sets {
                    i = self.set_intersection(vec![i, s.clone()], true)?;
                }
                Ok(i)
            }
            // Python falls off the end: None.
            _ => Err(Error::Attribute(
                "'NoneType' object has no attribute 'intersect'".into(),
            )),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DomainContextInternal {
    /// Whether the domain class has an `as_boolean` method (printing).
    fn domain_has_as_boolean(&self, d: &Expr) -> bool;
    /// The `frozenset` of an element as SymPy builds it: a FiniteSet of
    /// `(symbol, value)` Tuples.
    fn finite_elem_expr(&self, elem: &[(Expr, Expr)]) -> Result<Expr>;
    /// The limit `(x, set)` of an integral (`_process_limits`): `(x, inf,
    /// sup)` for an Interval (the Reals included).
    fn interval_limit(&self, x: &Expr, set: &Expr) -> Result<Expr>;
    /// `(intvl.left, intvl.right)`.
    fn interval_ends(&self, s: &Expr) -> Result<(Expr, Expr)>;
}

impl DomainContextInternal for crate::Context {
    fn domain_has_as_boolean(&self, d: &Expr) -> bool {
        !matches!(
            class_of(d),
            None | Some(C::RandomDomain | C::SingleDomain | C::MatrixDomain | C::DiscreteDomain)
        )
    }
    fn finite_elem_expr(&self, elem: &[(Expr, Expr)]) -> Result<Expr> {
        let items = elem
            .iter()
            .map(|(s, v)| self.tuple_(vec![s.clone(), v.clone()]))
            .collect();
        self.finite_set(items, true)
    }
    fn interval_limit(&self, x: &Expr, set: &Expr) -> Result<Expr> {
        match set.node() {
            Node::Compound(Compound::Interval | Compound::Reals, _) => {
                Ok(self.tuple_(vec![x.clone(), self.set_inf(set)?, self.set_sup(set)?]))
            }
            Node::Compound(Compound::Range, _) => {
                Err(Error::Type("use Interval or Relational, not Range".into()))
            }
            _ => Err(not_implemented("Relational or single Interval")),
        }
    }
    fn interval_ends(&self, s: &Expr) -> Result<(Expr, Expr)> {
        match s.node() {
            Node::Compound(Compound::Interval, a) => Ok((a[0].clone(), a[1].clone())),
            Node::Compound(Compound::FiniteSet, a) if !a.is_empty() => {
                Ok((a[0].clone(), a[a.len() - 1].clone()))
            }
            _ => Ok((self.set_inf(s)?, self.set_sup(s)?)),
        }
    }
}
