//! `collect` from `sympy/simplify/radsimp.py`: gather the coefficients of
//! powers of the given symbols.
//!
//! The patterns are matched with SymPy's `match`, so they may contain
//! `Wild`s. `func=` is applied by the Python layer.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::build::expand::Hints;
use crate::error::Error;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::{ordered, sympy_args};
use crate::per_node::PerNode;

/// `parse_term`'s result: `(sexpr, rat_expo, sym_expo, deriv)`.
#[derive(Clone)]
pub(crate) struct ParsedTerm {
    sexpr: Expr,
    rat: Expr,
    sym: Option<Expr>,
    deriv: Option<(Expr, Expr)>,
    /// `sexpr**rat` came from one exponential `exp(rat*tail)`. It isn't the
    /// principal power of `exp(tail)` when `rat` is a fraction and `tail`
    /// isn't real.
    exponential: bool,
}

/// `collect(..., distribute_order_term=...)` of the call in progress.
use crate::build::memo::DISTRIBUTE_ORDER;

/// Restores the `distribute_order_term` setting when dropped.
struct DistributeGuard(bool);

impl Drop for DistributeGuard {
    fn drop(&mut self) {
        DISTRIBUTE_ORDER.set(self.0);
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CollectContext {
    /// `collect(expr, syms, evaluate, exact, distribute_order_term)`.
    fn collect_opts_run(
        &self,
        expr: &Expr,
        syms: &[Expr],
        evaluate: bool,
        exact: Option<bool>,
        distribute_order_term: bool,
    ) -> Result<std::result::Result<Expr, Vec<(Expr, Expr)>>>;
    /// `rcollect(expr, *vars)`: `collect` applied recursively, to every
    /// sum of the expression tree.
    fn rcollect_vars(&self, expr: &Expr, vars: &[Expr]) -> Result<Expr>;
    /// [`Self::rcollect_vars`] with the subexpressions done so far.
    fn rcollect_in(&self, expr: &Expr, vars: &[Expr], known: &mut PerNode<Expr>) -> Result<Expr>;
    /// `collect(expr, syms, evaluate=evaluate, exact=exact)`: the collected
    /// expression, or with `evaluate = false` the `(key, value)` pairs in
    /// SymPy's dict order.
    fn collect_run(
        &self,
        expr: &Expr,
        syms: &[Expr],
        evaluate: bool,
        exact: Option<bool>,
    ) -> Result<std::result::Result<Expr, Vec<(Expr, Expr)>>>;
}

impl CollectContext for crate::Context {
    fn collect_opts_run(
        &self,
        expr: &Expr,
        syms: &[Expr],
        evaluate: bool,
        exact: Option<bool>,
        distribute_order_term: bool,
    ) -> Result<std::result::Result<Expr, Vec<(Expr, Expr)>>> {
        let _guard = DistributeGuard(DISTRIBUTE_ORDER.replace(distribute_order_term));
        self.collect_run(expr, syms, evaluate, exact)
    }
    fn rcollect_vars(&self, expr: &Expr, vars: &[Expr]) -> Result<Expr> {
        self.rcollect_in(expr, vars, &mut PerNode::default())
    }
    fn rcollect_in(&self, expr: &Expr, vars: &[Expr], known: &mut PerNode<Expr>) -> Result<Expr> {
        let args = sympy_args(expr);
        if !args.is_empty()
            && let Some(done) = known.get(expr)
        {
            return Ok(done);
        }
        let has = crate::traverse::post_order(std::slice::from_ref(expr))
            .iter()
            .any(|n| vars.contains(n));
        if args.is_empty() || !has {
            return Ok(expr.clone());
        }
        let new = args
            .iter()
            .map(|a| self.rcollect_in(a, vars, known))
            .collect::<Result<Vec<_>>>()?;
        let mut e = self.rebuild(expr.node(), new)?;
        if matches!(e.node(), Node::Add(_)) {
            e = match self.collect_run(&e, vars, true, Some(false))? {
                Ok(x) => x,
                Err(_) => unreachable!("evaluated"),
            };
        }
        if !expr.has_impure_opaque() {
            known.keep(expr, &e);
        }
        Ok(e)
    }
    fn collect_run(
        &self,
        expr: &Expr,
        syms: &[Expr],
        evaluate: bool,
        exact: Option<bool>,
    ) -> Result<std::result::Result<Expr, Vec<(Expr, Expr)>>> {
        self.check_owned(expr)?;
        // Symbols other than x and -x, and patterns without Wilds, are
        // replaced by Dummies.
        let is_simple = |s: &Expr| {
            let sym = |e: &Expr| matches!(e.node(), Node::Symbol(w) if !w.is_wild_function());
            sym(s)
                || sym(&self.neg_(s))
                || crate::traverse::post_order(std::slice::from_ref(s))
                    .iter()
                    .any(|n| matches!(n.node(), Node::Symbol(w) if w.is_wild()))
        };
        let nonsyms: Vec<Expr> = syms.iter().filter(|s| !is_simple(s)).cloned().collect();
        if !nonsyms.is_empty() {
            let mut reps: Vec<(Expr, Expr)> = vec![];
            for s in &nonsyms {
                // `Dummy(**assumptions(i))`: commutative, as SymPy's
                // assumptions() reports for a non-symbol.
                let d = self.dummy(None, &[(crate::assume::Fact::Commutative, true)], None)?;
                reps.push((s.clone(), d));
            }
            let syms2: Vec<Expr> = syms
                .iter()
                .map(|s| {
                    reps.iter()
                        .find(|(k, _)| k == s)
                        .map_or_else(|| s.clone(), |(_, d)| d.clone())
                })
                .collect();
            // `expr.subs(reps)`: the larger expressions first.
            let mut order = reps.clone();
            order.sort_by(|(a, _), (b, _)| {
                crate::order::node_count(b)
                    .partial_cmp(&crate::order::node_count(a))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| crate::order::sort_key(a).cmp(&crate::order::sort_key(b)))
            });
            let mut e = expr.clone();
            for (k, d) in &order {
                e = self.subs_(&e, k, d)?;
            }
            let rv = self.collect_run(&e, &syms2, evaluate, exact)?;
            let urep: ExprMap<Expr> = reps.iter().map(|(k, d)| (d.clone(), k.clone())).collect();
            return Ok(match rv {
                Ok(x) => Ok(self.xreplace_one(&x, &urep)),
                Err(pairs) => Err(pairs
                    .into_iter()
                    .map(|(k, v)| {
                        let k = urep.get(&k).cloned().unwrap_or(k);
                        (self.xreplace_one(&k, &urep), self.xreplace_one(&v, &urep))
                    })
                    .collect()),
            });
        }
        let mut syms = syms.to_vec();
        if exact.is_none() {
            let mut extra: Vec<Expr> = vec![];
            for i in self.make_add_args(expr) {
                let fs = self.free_symbols(&i);
                if !syms.iter().any(|s| fs.contains(s)) || syms.contains(&i) {
                    continue;
                }
                if !matches!(i.node(), Node::Mul(_)) && !syms.contains(&i) {
                    if !extra.contains(&i) {
                        extra.push(i);
                    }
                } else {
                    // `i._new_rawargs(*i.as_coeff_mul(*syms)[1])`
                    let dep: Vec<Expr> = sympy_args(&i)
                        .into_iter()
                        .filter(|a| {
                            let fa = self.free_symbols(a);
                            syms.iter().any(|s| fa.contains(s))
                        })
                        .collect();
                    let g = self.mul_unevaluated(dep)?;
                    if !syms.contains(&g) && !extra.contains(&g) {
                        extra.push(g);
                    }
                }
            }
            let simple = extra
                .iter()
                .all(|i| matches!(i.node(), Node::Pow([b, _]) if syms.contains(b)));
            ordered(&mut extra);
            syms.extend(extra);
            if !simple {
                return self.collect_run(expr, &syms, evaluate, Some(false));
            }
        }
        let exact = exact.unwrap_or(false);
        if evaluate {
            match expr.node() {
                Node::Add(_) => {
                    // The order term is left out and added back.
                    let o = self.get_o(expr);
                    let mut parts = vec![];
                    for a in sympy_args(expr) {
                        if Some(&a) != o.as_ref() {
                            parts.push(self.collect_evaluated(&a, &syms, exact)?);
                        }
                    }
                    parts.extend(o);
                    let e = self.add_(parts);
                    let pairs = self.collect_core(&e, &syms, exact)?;
                    return Ok(Ok(self.collect_recombine(pairs)?));
                }
                Node::Mul(_) => {
                    let mut parts = vec![];
                    for a in sympy_args(expr) {
                        parts.push(self.collect_evaluated(&a, &syms, exact)?);
                    }
                    return Ok(Ok(self.mul_(parts)));
                }
                Node::Pow([b, x]) => {
                    let b = self.collect_evaluated(b, &syms, exact)?;
                    return Ok(Ok(self.pow_(&b, x)));
                }
                _ => {}
            }
            let pairs = self.collect_core(expr, &syms, exact)?;
            return Ok(Ok(self.collect_recombine(pairs)?));
        }
        Ok(Err(self.collect_core(expr, &syms, exact)?))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait CollectContextInternal {
    /// Source uses Add(*(key*value ...)): explicit addition of operator
    /// products, not Mul(key, value). Interval coefficients distinguish them.
    fn collect_recombine(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr>;
    fn collect_evaluated(&self, e: &Expr, syms: &[Expr], exact: bool) -> Result<Expr>;
    /// `expand_power_base(e, deep=False)`.
    fn epb(&self, e: &Expr) -> Expr;
    /// `parse_derivative(deriv)`.
    fn parse_derivative(&self, d: &Expr) -> Result<(Expr, (Expr, Expr))>;
    /// `deriv.variables`: each variable repeated by its count.
    fn derivative_variables(&self, d: &Expr) -> Vec<Expr>;
    /// `parse_term(expr)`.
    fn parse_term(&self, e: &Expr) -> Result<ParsedTerm>;
    /// `base**e` for the parsed term `t`, with the exponent of an
    /// exponential kept inside it.
    fn parsed_power(&self, t: &ParsedTerm, base: &Expr, e: &Expr) -> Expr;
    /// `make_expression(terms)`.
    fn make_expression(&self, terms: &[ParsedTerm]) -> Result<Expr>;
    /// `parse_expression(terms, pattern)`.
    #[allow(clippy::type_complexity)]
    fn parse_expression(
        &self,
        terms: &[Option<ParsedTerm>],
        pattern: &Expr,
        exact: bool,
    ) -> Result<Option<(Vec<ParsedTerm>, Vec<ParsedTerm>, Option<Expr>, bool)>>;
    /// The body of `collect` after the evaluate recursion: `(key, value)`
    /// pairs in insertion order, `1: disliked` last.
    fn collect_core(&self, expr: &Expr, syms: &[Expr], exact: bool) -> Result<Vec<(Expr, Expr)>>;
}

impl CollectContextInternal for crate::Context {
    fn collect_recombine(&self, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
        let terms = pairs
            .into_iter()
            .map(|(key, value)| self.py_mul(&key, &value))
            .collect::<Result<Vec<_>>>()?;
        Ok(self.add_(terms))
    }
    fn collect_evaluated(&self, e: &Expr, syms: &[Expr], exact: bool) -> Result<Expr> {
        match crate::recursion::nested(|| self.collect_run(e, syms, true, Some(exact)))?? {
            Ok(x) => Ok(x),
            Err(_) => unreachable!("evaluated"),
        }
    }
    fn epb(&self, e: &Expr) -> Expr {
        self.expand_with(
            e,
            &Hints {
                deep: false,
                power_base: true,
                power_exp: false,
                mul: false,
                log: false,
                multinomial: false,
                basic: false,
                complex: false,
                trig: false,
                force: false,
                factor: false,
            },
        )
    }
    fn parse_derivative(&self, d: &Expr) -> Result<(Expr, (Expr, Expr))> {
        let Node::Compound(Compound::Derivative, a) = d.node() else {
            unreachable!("a Derivative");
        };
        // Derivative(expr, (v1, n1), ...): `variables` repeats each var.
        let vars = self.derivative_variables(d);
        let (mut expr, sym) = (a[0].clone(), vars[0].clone());
        let mut order: i64 = 1;
        for s in &vars[1..] {
            if *s == sym {
                order += 1;
            } else {
                return Err(Error::Unsupported(
                    "Improve MV Derivative support in collect".into(),
                ));
            }
        }
        while let Node::Compound(Compound::Derivative, inner) = expr.node() {
            let ivars = self.derivative_variables(&expr);
            let s0 = ivars[0].clone();
            if ivars.iter().any(|s| *s != s0) {
                return Err(Error::Unsupported(
                    "Improve MV Derivative support in collect".into(),
                ));
            }
            if s0 == sym {
                order += ivars.len() as i64;
                expr = inner[0].clone();
            } else {
                break;
            }
        }
        Ok((expr, (sym, self.int(order))))
    }
    fn derivative_variables(&self, d: &Expr) -> Vec<Expr> {
        let mut out = vec![];
        for vc in &d.args()[1..] {
            let (v, n) = (&vc.args()[0], &vc.args()[1]);
            let k = match n.as_number() {
                Some(Number::Integer(i)) => i.to_i64().unwrap_or(1),
                _ => 1,
            };
            for _ in 0..k {
                out.push(v.clone());
            }
        }
        out
    }
    fn parse_term(&self, e: &Expr) -> Result<ParsedTerm> {
        let mut rat = self.one();
        let mut sym = None;
        let mut sexpr = e.clone();
        let mut deriv = None;
        let mut exponential = false;
        let is_rational = |x: &Expr| {
            matches!(
                x.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            )
        };
        match e.node() {
            Node::Pow([b, x]) => {
                if matches!(b.node(), Node::Compound(Compound::Derivative, _)) {
                    let (s, d) = self.parse_derivative(b)?;
                    sexpr = s;
                    deriv = Some(d);
                } else {
                    sexpr = b.clone();
                }
                if matches!(b.node(), Node::Special(Special::E)) {
                    if is_rational(x) {
                        sexpr = self.special(Special::E);
                        rat = x.clone();
                    } else if matches!(x.node(), Node::Mul(_)) {
                        let (c, tail) = self.as_coeff_mul_rational(x);
                        sexpr = self.func_(Func::Exp, vec![tail]);
                        rat = c.expr(self);
                        exponential = true;
                    }
                } else if crate::build::num::Coeff::of(x).is_some_and(|c| c.is_number_class()) {
                    rat = x.clone();
                } else {
                    // `coeff, tail = exp.as_coeff_Mul()`; coeff is a Number.
                    let (c, tail) = self.as_coeff_mul(x);
                    if c.is_number_class() {
                        rat = c.expr(self);
                        sym = Some(tail);
                    } else {
                        sym = Some(x.clone());
                    }
                }
            }
            Node::Func(Func::Exp, a) => {
                let arg = &a[0];
                if is_rational(arg) {
                    sexpr = self.special(Special::E);
                    rat = arg.clone();
                } else if matches!(arg.node(), Node::Mul(_)) {
                    let (c, tail) = self.as_coeff_mul_rational(arg);
                    sexpr = self.func_(Func::Exp, vec![tail]);
                    rat = c.expr(self);
                    exponential = true;
                }
            }
            Node::Compound(Compound::Derivative, _) => {
                let (s, d) = self.parse_derivative(e)?;
                sexpr = s;
                deriv = Some(d);
            }
            _ => {}
        }
        Ok(ParsedTerm {
            sexpr,
            rat,
            sym,
            deriv,
            exponential,
        })
    }
    fn parsed_power(&self, t: &ParsedTerm, base: &Expr, e: &Expr) -> Expr {
        match base.node() {
            Node::Func(Func::Exp, a) if t.exponential => {
                self.func_(Func::Exp, vec![self.mul_(vec![e.clone(), a[0].clone()])])
            }
            Node::Pow([b, x]) if t.exponential && matches!(b.node(), Node::Special(Special::E)) => {
                self.pow_(b, &self.mul_(vec![e.clone(), x.clone()]))
            }
            _ => self.pow_(base, e),
        }
    }
    fn make_expression(&self, terms: &[ParsedTerm]) -> Result<Expr> {
        let mut product = vec![];
        for t in terms {
            let mut term = t.sexpr.clone();
            if let Some((var, order)) = &t.deriv {
                let n = match order.as_number() {
                    Some(Number::Integer(i)) => i.to_i64().unwrap_or(0),
                    _ => 0,
                };
                for _ in 0..n {
                    term = self.derivative_(&term, vec![(var.clone(), self.one())], false)?;
                }
            }
            match &t.sym {
                None => {
                    if t.rat.is_one() {
                        product.push(term);
                    } else {
                        product.push(self.parsed_power(t, &term, &t.rat));
                    }
                }
                Some(s) => {
                    product.push(self.pow_(&term, &self.mul_(vec![t.rat.clone(), s.clone()])))
                }
            }
        }
        Ok(self.mul_(product))
    }
    #[allow(clippy::type_complexity)]
    fn parse_expression(
        &self,
        terms: &[Option<ParsedTerm>],
        pattern: &Expr,
        exact: bool,
    ) -> Result<Option<(Vec<ParsedTerm>, Vec<ParsedTerm>, Option<Expr>, bool)>> {
        let pattern = self.make_mul_args(pattern);
        let live = terms.iter().filter(|t| t.is_some()).count();
        if live < pattern.len() {
            return Ok(None);
        }
        let pattern: Vec<ParsedTerm> = pattern
            .iter()
            .map(|p| self.parse_term(p))
            .collect::<Result<_>>()?;
        let mut terms: Vec<Option<ParsedTerm>> = terms.to_vec();
        let mut elems = vec![];
        let mut common: Option<Expr> = None;
        let mut has_deriv = false;
        for e in &pattern {
            if crate::build::num::Coeff::of(&e.sexpr).is_some_and(|c| c.is_number_class())
                && e.rat.is_one()
                && e.sym.is_none()
            {
                continue;
            }
            let mut found = false;
            for slot in terms.iter_mut() {
                let Some(t) = slot.as_ref() else {
                    continue;
                };
                if t.deriv.is_some() {
                    has_deriv = true;
                }
                // `term.match(elem) is not None and (t_sym == e_sym or
                // t_sym.match(e_sym) is not None)`
                let matches =
                    |x: &Expr, p: &Expr| self.matches(p, x, &Default::default(), false).is_some();
                let sym_ok = t.sym == e.sym
                    || matches!((&t.sym, &e.sym), (Some(ts), Some(es)) if matches(ts, es));
                if matches(&t.sexpr, &e.sexpr) && sym_ok {
                    if !exact {
                        let expo = self.div_(&t.rat, &e.rat);
                        common = Some(match &common {
                            None => expo,
                            Some(c) if *c != expo => self.one(),
                            Some(c) => c.clone(),
                        });
                    } else if e.rat != t.rat || e.deriv != t.deriv {
                        continue;
                    }
                    elems.push(slot.take().unwrap());
                    found = true;
                    break;
                }
            }
            if !found {
                return Ok(None);
            }
        }
        Ok(Some((
            terms.into_iter().flatten().collect(),
            elems,
            common,
            has_deriv,
        )))
    }
    fn collect_core(&self, expr: &Expr, syms: &[Expr], exact: bool) -> Result<Vec<(Expr, Expr)>> {
        let syms: Vec<Expr> = syms.iter().map(|s| self.epb(s)).collect();
        // distribute_order_term=True: an order term free of the patterns is
        // removed and added back to every coefficient.
        let mut expr = expr.clone();
        let mut order_term = if DISTRIBUTE_ORDER.get() {
            self.get_o(&expr)
        } else {
            None
        };
        if let Some(o) = &order_term {
            if syms
                .iter()
                .any(|s| crate::build::matching::has_subexpr(o, s))
            {
                order_term = None;
            } else {
                expr = self.remove_o(&expr);
            }
        }
        let summa: Vec<Expr> = self
            .make_add_args(&expr)
            .iter()
            .map(|t| self.epb(t))
            .collect();
        let mut collected: Vec<(Expr, Vec<Expr>)> = vec![];
        let mut disliked = self.zero();
        for product in summa {
            crate::recursion::go_on()?;
            // args_cnc(split_1=False): the noncommutative factors keep
            // their order, after the (ordered) commutative ones.
            let mut args = self.make_mul_args(&product);
            let nc = match args.iter().position(|a| !crate::assume::commutes(a)) {
                Some(i) => args.split_off(i),
                None => vec![],
            };
            ordered(&mut args);
            args.extend(nc);
            let mut terms: Vec<Option<ParsedTerm>> = args
                .iter()
                .map(|a| self.parse_term(a).map(Some))
                .collect::<Result<_>>()?;
            let mut small_first = true;
            let mut matched = false;
            for symbol in &syms {
                if matches!(symbol.node(), Node::Compound(Compound::Derivative, _)) && small_first {
                    terms.reverse();
                    small_first = !small_first;
                }
                if let Some((rest, elems, _common, has_deriv)) =
                    self.parse_expression(&terms, symbol, exact)?
                {
                    if !crate::assume::commutes(symbol) {
                        return Err(crate::Error::Attribute(
                            "Can not collect noncommutative symbol".into(),
                        ));
                    }
                    let index = if !has_deriv {
                        let margs: Vec<Expr> = elems
                            .iter()
                            .map(|el| {
                                let e = match &el.sym {
                                    None => el.rat.clone(),
                                    Some(s) => self.mul_(vec![el.rat.clone(), s.clone()]),
                                };
                                self.parsed_power(el, &el.sexpr, &e)
                            })
                            .collect();
                        self.mul_(margs)
                    } else {
                        self.make_expression(&elems)?
                    };
                    let rest = self.epb(&self.make_expression(&rest)?);
                    let index = self.epb(&index);
                    match collected.iter_mut().find(|(k, _)| *k == index) {
                        Some(e) => e.1.push(rest),
                        None => collected.push((index, vec![rest])),
                    }
                    matched = true;
                    break;
                }
            }
            if !matched {
                // `disliked += product`
                disliked = self.py_add(&disliked, &product)?;
            }
        }
        let mut out: Vec<(Expr, Expr)> = collected
            .into_iter()
            .map(|(k, v)| (k, self.add_(v)))
            .collect();
        if !disliked.is_zero() {
            let one = self.one();
            match out.iter_mut().find(|(k, _)| *k == one) {
                Some(e) => e.1 = disliked,
                None => out.push((one, disliked)),
            }
        }
        if let Some(o) = order_term {
            if out.is_empty() {
                // The expression may consist solely of its order term.
                out.push((self.one(), o));
            } else {
                for (_, v) in out.iter_mut() {
                    *v = self.add_(vec![v.clone(), o.clone()]);
                }
            }
        }
        Ok(out)
    }
}
