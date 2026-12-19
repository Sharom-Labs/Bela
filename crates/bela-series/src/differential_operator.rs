//! Exact differential-operator formulae. The fresh operand is not a scalar
//! symbol: differentiation during formula capture must not make it constant.
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use bela_core::assume::Fact;
use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind};
use bela_core::traverse::{has, has_where, post_order_objects};
use bela_core::{Compound, Context, Error, Expr, Func, Node, Number, Result};

mod ground_enclosure;

pub mod spectrum;

struct Operand;
impl OpaqueDef for Operand {
    fn is_pure(&self) -> bool {
        true
    }
    fn needs_host(&self) -> bool {
        false
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

pub fn operand(c: &Context) -> Expr {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    let class = CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "OperatorOperand".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Expr,
                precedence: None,
                given: vec![(Fact::Commutative, true)],
                fact_hooks: 0,
                hooks: 0,
            },
            Box::new(Operand),
        )
        .expect("consistent operand class")
    });
    c.intern(Node::Opaque(class.clone(), vec![c.real_dummy("u")].into()))
}

pub fn has_operand(e: &Expr) -> bool {
    e.has_opaque()
        && has_where(
            e,
            |n| matches!(n.node(), Node::Opaque(c, _) if c.def().as_any().is::<Operand>()),
        )
}

#[derive(Clone)]
pub struct Formula {
    operand: Expr,
    body: Expr,
}

#[derive(Clone)]
pub enum Linearity {
    Linear,
    Nonlinear(Expr),
    Undecided(Expr),
}

fn derivative_word(args: &[Expr]) -> Option<Vec<(Expr, Expr)>> {
    args.iter()
        .map(|v| match v.node() {
            Node::Compound(Compound::Tuple, a)
                if a.len() == 2 && matches!(a[0].node(), Node::Symbol(_)) =>
            {
                let Some(Number::Integer(k)) = a[1].as_number() else {
                    return None;
                };
                k.to_i64().filter(|&k| (0..=32).contains(&k))?;
                Some((a[0].clone(), a[1].clone()))
            }
            _ => None,
        })
        .collect()
}

impl Formula {
    pub fn new(operand: Expr, body: Expr) -> Self {
        Self { operand, body }
    }
    pub fn body(&self) -> &Expr {
        &self.body
    }

    pub fn apply(&self, c: &Context, value: &Expr) -> Result<Expr> {
        c.check_all([&self.body, value])?;
        let mut memo = HashMap::<usize, Expr>::new();
        for e in post_order_objects(std::slice::from_ref(&self.body)) {
            let out = if e == self.operand {
                value.clone()
            } else {
                let args: Vec<_> = e.args().iter().map(|a| memo[&a.id()].clone()).collect();
                if args.iter().zip(e.args()).all(|(a, b)| a.id() == b.id()) {
                    e.clone()
                } else if matches!(e.node(), Node::Compound(Compound::Derivative, _)) {
                    if let Some(word) = derivative_word(&args[1..]) {
                        if has_operand(&args[0]) {
                            c.derivative(&args[0], &word, false)?
                        } else {
                            word.into_iter()
                                .try_fold(args[0].clone(), |current, step| {
                                    c.derivative(&current, &[step], true)
                                })?
                        }
                    } else {
                        c.rebuild_raw(e.node(), args)
                    }
                } else {
                    c.rebuild(e.node(), args)?
                }
            };
            memo.insert(e.id(), out);
        }
        Ok(memo.remove(&self.body.id()).expect("visited operator body"))
    }

    /// Coordinate named by the differential formula, if unique.
    pub fn coordinate(&self) -> Option<Expr> {
        let mut coordinate = None;
        for e in post_order_objects(std::slice::from_ref(&self.body)) {
            if let Node::Compound(Compound::Derivative, args) = e.node()
                && has(&args[0], &self.operand)
            {
                for (v, _) in derivative_word(&args[1..])? {
                    if coordinate.as_ref().is_some_and(|x| x != &v) {
                        return None;
                    }
                    coordinate = Some(v);
                }
            }
        }
        coordinate.or_else(|| {
            let id = self.operand.args().first()?;
            let mut symbols = self.body.context().free_symbols(&self.body);
            symbols.retain(|s| s != id);
            (symbols.len() == 1)
                .then(|| symbols.into_iter().next())
                .flatten()
        })
    }

    pub fn compose(&self, c: &Context, inner: &Self) -> Result<Self> {
        let argument = operand(c);
        let body = self.apply(c, &inner.apply(c, &argument)?)?;
        Ok(Self::new(argument, body))
    }

    pub fn linearity(&self, c: &Context) -> Result<Linearity> {
        // Normalize polynomial combinations first so e.g. (u+1)^2-u^2-1
        // is not declared nonlinear simply from its spelling.
        let body = c.expand(&self.body)?;
        let mut nonlinear = Vec::new();
        for term in c.make_add_args(&body) {
            if term.is_zero() {
                continue;
            }
            match self.degree(&term, 0) {
                Some(1) => {}
                Some(_) => nonlinear.push(term),
                None => return Ok(Linearity::Undecided(term)),
            }
        }
        Ok(match nonlinear.as_slice() {
            [] => Linearity::Linear,
            [term] if self.nonzero_monomial(term) => Linearity::Nonlinear(term.clone()),
            [term, ..] => Linearity::Undecided(term.clone()),
        })
    }

    // A product of formal jet components and proved nonzero scalars can
    // be witnessed on polynomial inputs. Unknown coefficients, unresolved
    // cancellations, and derivatives of nonlinear expressions are not a
    // proof of nonlinearity.
    fn nonzero_monomial(&self, term: &Expr) -> bool {
        if term == &self.operand {
            return true;
        }
        if !has(term, &self.operand) {
            return bela_core::assume::facts(term).zero() == Some(false);
        }
        match term.node() {
            Node::Mul(a) => a.iter().all(|f| self.nonzero_monomial(f)),
            Node::Pow([a, b]) if matches!(b.as_number(), Some(Number::Integer(k)) if !k.is_negative()) => {
                self.nonzero_monomial(a)
            }
            Node::Compound(Compound::Derivative, a) => {
                a.first() == Some(&self.operand) && derivative_word(&a[1..]).is_some()
            }
            _ => false,
        }
    }

    fn degree(&self, term: &Expr, depth: usize) -> Option<usize> {
        if depth > 64 {
            return None;
        }
        if term == &self.operand {
            return Some(1);
        }
        if !has(term, &self.operand) {
            return Some(0);
        }
        match term.node() {
            Node::Add(args) => {
                let first = self.degree(&args[0], depth + 1)?;
                args.iter()
                    .all(|a| self.degree(a, depth + 1) == Some(first))
                    .then_some(first)
            }
            Node::Mul(args) => args
                .iter()
                .try_fold(0usize, |n, a| n.checked_add(self.degree(a, depth + 1)?)),
            Node::Pow([a, b]) => {
                let Some(Number::Integer(n)) = b.as_number() else {
                    return None;
                };
                self.degree(a, depth + 1)?
                    .checked_mul(usize::try_from(n.to_i64()?).ok()?)
            }
            Node::Compound(Compound::Derivative, args) => {
                derivative_word(&args[1..])?;
                // Differentiation preserves homogeneity in the input; it
                // need not preserve nonzero nonlinear terms.
                (self.degree(&args[0], depth + 1)? == 1).then_some(1)
            }
            _ => None,
        }
    }

    pub fn require_linear(&self, c: &Context) -> Result<()> {
        match self.linearity(c)? {
            Linearity::Linear => Ok(()),
            Linearity::Nonlinear(t) => Err(Error::InvalidArgument(format!(
                "operator is not linear: term {t}"
            ))),
            Linearity::Undecided(t) => Err(Error::Unsupported(format!(
                "operator is not proved linear: term {t}"
            ))),
        }
    }

    /// Extract a scalar ordinary differential operator in collected form.
    /// Coordinate-independent multiplication may have no coordinate yet.
    pub fn ode(
        &self,
        c: &Context,
        variable: Option<&Expr>,
    ) -> Result<(Option<Expr>, BTreeMap<usize, Expr>)> {
        self.require_linear(c)?;
        let mut variable = variable.cloned();
        let terms = self.collect(c, &c.expand(&self.body)?, &mut variable, 0)?;
        Ok((variable, terms))
    }

    fn collect(
        &self,
        c: &Context,
        e: &Expr,
        x: &mut Option<Expr>,
        depth: usize,
    ) -> Result<BTreeMap<usize, Expr>> {
        let unsupported =
            || Error::Unsupported(format!("could not collect ordinary differential term {e}"));
        if depth > 64 {
            return Err(unsupported());
        }
        if e.is_zero() {
            return Ok(BTreeMap::new());
        }
        if e == &self.operand {
            return Ok(BTreeMap::from([(0, c.one())]));
        }
        match e.node() {
            Node::Add(args) => {
                let mut out = BTreeMap::new();
                for e in args.iter() {
                    for (order, a) in self.collect(c, e, x, depth + 1)? {
                        accumulate(c, &mut out, order, a)?;
                    }
                }
                Ok(out)
            }
            Node::Mul(args) => {
                let mut input = None;
                let mut factors = Vec::new();
                for f in args.iter() {
                    if has(f, &self.operand) {
                        if input.replace(f).is_some() {
                            return Err(unsupported());
                        }
                    } else {
                        factors.push(f.clone());
                    }
                }
                let coefficient = c.mul(factors)?;
                self.collect(c, input.ok_or_else(unsupported)?, x, depth + 1)?
                    .into_iter()
                    .map(|(order, a)| Ok((order, c.mul([coefficient.clone(), a])?)))
                    .collect()
            }
            Node::Compound(Compound::Derivative, args) => {
                let mut out = self.collect(c, &args[0], x, depth + 1)?;
                for (v, order) in derivative_word(&args[1..]).ok_or_else(unsupported)? {
                    if x.as_ref().is_some_and(|bound| bound != &v) {
                        return Err(unsupported());
                    }
                    *x = Some(v.clone());
                    let Some(Number::Integer(order)) = order.as_number() else {
                        return Err(unsupported());
                    };
                    let order = order.to_i64().ok_or_else(unsupported)? as usize;
                    if out.last_key_value().is_some_and(|(k, _)| k + order > 16) {
                        return Err(unsupported());
                    }
                    for _ in 0..order {
                        let mut next = BTreeMap::new();
                        for (k, a) in out {
                            accumulate(c, &mut next, k, c.diff1(&a, &v)?)?;
                            accumulate(c, &mut next, k + 1, a)?;
                        }
                        out = next;
                    }
                }
                Ok(out)
            }
            _ => Err(unsupported()),
        }
    }

    /// Formal differential adjoint, before imposing a Hilbert-space domain.
    pub fn adjoint(&self, c: &Context) -> Result<Self> {
        let (variable, coefficients) = self.ode(c, None)?;
        let argument = operand(c);
        let mut terms = Vec::new();
        for (k, a) in coefficients {
            let a = c.func_r(Func::Conjugate, vec![a])?;
            if k == 0 {
                terms.push(c.mul([a, argument.clone()])?);
                continue;
            }
            let x = variable.as_ref().expect("nonzero order has a coordinate");
            // (-D)^k(conjugate(a) u) by Leibniz. Use a held derivative
            // only on the operand, keeping the result in collected form.
            let mut binomial = 1i64;
            for j in 0..=k {
                let derivative = c.derivative(&a, &[(x.clone(), c.int_((k - j) as i64))], true)?;
                let input = if j == 0 {
                    argument.clone()
                } else {
                    c.derivative(&argument, &[(x.clone(), c.int_(j as i64))], false)?
                };
                let sign = if k % 2 == 0 { 1 } else { -1 };
                terms.push(c.mul([c.int_(sign * binomial), derivative, input])?);
                binomial = binomial * (k - j) as i64 / (j + 1) as i64;
            }
        }
        Ok(Self::new(argument, c.add(terms)?))
    }
}

fn accumulate(
    c: &Context,
    out: &mut BTreeMap<usize, Expr>,
    order: usize,
    coefficient: Expr,
) -> Result<()> {
    let coefficient = match out.remove(&order) {
        Some(old) => c.add([old, coefficient])?,
        None => coefficient,
    };
    if !coefficient.is_zero() {
        out.insert(order, coefficient);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
