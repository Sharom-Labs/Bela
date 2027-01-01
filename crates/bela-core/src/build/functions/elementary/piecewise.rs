//! `Piecewise` and `ExprCondPair` (sympy/functions/elementary/
//! piecewise.py): construction, `eval` with `_piecewise_collapse_arguments`,
//! and the rules other operations need (derivatives, powers, evalf).

use super::func::raise_eval;
use crate::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::number::Number;

fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

/// The `(expr, cond)` of an `ExprCondPair` node.
pub fn pair(e: &Expr) -> Option<(&Expr, &Expr)> {
    match e.node() {
        Node::Compound(Compound::ExprCondPair, a) => Some((&a[0], &a[1])),
        _ => None,
    }
}

impl Context {
    /// `ExprCondPair(expr, cond)`, checked to belong to this context.
    pub fn expr_cond_pair_new(&self, e: &Expr, c: &Expr) -> Result<Expr> {
        self.check_all(&[e.clone(), c.clone()])?;
        let c = self.expr_cond(c)?;
        Ok(self.expr_cond_pair(e, &c))
    }

    /// `ExprCondPair(expr, cond)` for a Boolean `cond`.
    pub fn expr_cond_pair(&self, e: &Expr, c: &Expr) -> Expr {
        self.intern(Node::Compound(
            Compound::ExprCondPair,
            vec![e.clone(), c.clone()].into(),
        ))
    }

    /// `Piecewise(*pairs, evaluate=evaluate)` (`Piecewise.__new__`): pairs
    /// with a false condition go, and those after a true one.
    pub fn piecewise(&self, pairs: Vec<(Expr, Expr)>, evaluate: bool) -> Expr {
        let mut newargs: Vec<(Expr, Expr)> = vec![];
        for (e, c) in pairs {
            let c = match self.expr_cond(&c) {
                Ok(c) => c,
                Err(error) => {
                    raise_eval(error);
                    return self.intern(Node::Func(
                        Func::Piecewise,
                        vec![self.expr_cond_pair(&e, &c)].into(),
                    ));
                }
            };
            if is_false(&c) {
                continue;
            }
            let stop = is_true(&c);
            newargs.push((e, c));
            if stop {
                break;
            }
        }
        if evaluate {
            if let Some(r) = self.piecewise_eval(&newargs) {
                return r;
            }
        } else if newargs.len() == 1 && is_true(&newargs[0].1) {
            return newargs.pop().unwrap().0;
        }
        let args: Vec<Expr> = newargs
            .iter()
            .map(|(e, c)| self.expr_cond_pair(e, c))
            .collect();
        self.intern(Node::Func(Func::Piecewise, args.into()))
    }

    /// `func_(Piecewise, args)`: the arguments are `ExprCondPair`s.
    pub(crate) fn eval_piecewise_func(&self, args: &[Expr]) -> Option<Expr> {
        let mut pairs = vec![];
        for a in args {
            let Some((e, c)) = pair(a) else {
                raise_eval(crate::Error::Type(
                    "Piecewise arguments must be (expr, cond) pairs".into(),
                ));
                return None;
            };
            pairs.push((e.clone(), c.clone()));
        }
        Some(self.piecewise(pairs, true))
    }

    /// `Piecewise.eval(*args)`.
    fn piecewise_eval(&self, args: &[(Expr, Expr)]) -> Option<Expr> {
        if args.is_empty() {
            return Some(self.special(Special::NaN));
        }
        if args.len() == 1 && is_true(&args[0].1) {
            return Some(args[0].0.clone());
        }
        let newargs = match self.piecewise_collapse(args) {
            Ok(v) => v,
            Err(e) => {
                raise_eval(e);
                return None;
            }
        };
        let missing = newargs.len() != args.len();
        let same = newargs.iter().zip(args).all(|(a, b)| a == b);
        if newargs.is_empty() {
            raise_eval(crate::Error::InvalidArgument(
                "\nThere are no conditions (or none that are not trivially false) to\ndefine an expression."
                    .into(),
            ));
            return None;
        }
        if missing || !same {
            // `cls(*newargs)` evaluates again, and canonical conditions can
            // keep changing (`x + 1/x >= z - x` under `cancel`): SymPy then
            // recurses until `RecursionError`, so the recursion is bounded
            // (and the error deferred) the same way.
            return crate::recursion::nested(|| self.piecewise(newargs, true)).ok();
        }
        None
    }

    /// `cond.replace(lambda _: _.is_Relational, _canonical_coeff)`.
    fn replace_relationals(&self, c: &Expr) -> Result<Expr> {
        match c.node() {
            Node::Compound(k, a) if k.is_relational() => {
                let args: Vec<Expr> = a
                    .iter()
                    .map(|x| self.replace_relationals(x))
                    .collect::<Result<_>>()?;
                let r = if args.as_slice() == &a[..] {
                    c.clone()
                } else {
                    self.relational(*k, &args[0], &args[1])?
                };
                self.settled_relational(r)
            }
            Node::Compound(k, a) if k.is_boolean() => {
                let args: Vec<Expr> = a
                    .iter()
                    .map(|x| self.replace_relationals(x))
                    .collect::<Result<_>>()?;
                if args.as_slice() == &a[..] {
                    Ok(c.clone())
                } else {
                    self.logic_rebuild(*k, args)
                }
            }
            _ => Ok(c.clone()),
        }
    }

    /// The form of `rel` that `canonical_coeff` keeps. Where it has none, as
    /// when each side has a minus sign to extract for the other's, `rel`
    /// stays: a `Piecewise` would be rewritten for ever.
    fn settled_relational(&self, rel: Expr) -> Result<Expr> {
        let mut form = rel.clone();
        for _ in 0..8 {
            if !matches!(form.node(), Node::Compound(k, _) if k.is_relational()) {
                return Ok(form);
            }
            let next = self.canonical_coeff(&form)?;
            if next == form {
                return Ok(form);
            }
            form = next;
        }
        Ok(rel)
    }

    /// `_canonical_coeff(rel)`: `-2*x + 1 < 0` as `x > 1/2`.
    pub fn canonical_coeff(&self, rel: &Expr) -> Result<Expr> {
        let rel = self.rel_canonical(rel)?;
        let Node::Compound(k, a) = rel.node() else {
            return Ok(rel);
        };
        if !k.is_relational() {
            return Ok(rel);
        }
        let (lhs0, rhs0) = (&a[0], &a[1]);
        // `1 = Integral(...)`: there is no coefficient to divide by.
        if lhs0.as_number().is_some() {
            let different = matches!(k, Compound::Equality | Compound::Unequality)
                && crate::assume::facts(&self.py_sub(rhs0, lhs0)?).zero() == Some(false);
            return Ok(if different {
                self.boolean(*k == Compound::Unequality)
            } else {
                rel
            });
        }
        // is_Boolean is a class flag, not isinstance(Boolean): relationals
        // and Contains inherit Boolean without advertising that flag.
        if matches!(rhs0.node(), Node::Special(s) if s.is_boolean())
            || crate::boolean_support::is_boolean_function(rhs0)
            || matches!(rhs0.node(), Node::Func(Func::Isnan | Func::Isinf, _))
        {
            return Ok(rel);
        }
        if !super::logic::is_expr(lhs0) {
            return self.logic_unevaluated(reversed(*k), vec![rhs0.clone(), lhs0.clone()]);
        }
        // `b, l = rel.lhs.as_coeff_Add(rational=True)`
        let (b, l) = self.as_coeff_add_rational(lhs0);
        // `m, lhs = l.as_coeff_Mul(rational=True)`
        let (m, lhs) = self.as_coeff_mul_rational_(&l);
        // These Basic-only Boolean classes have no scalar __sub__. Do not
        // silently intern an Add containing a relation or predicate.
        if matches!(rhs0.node(), Node::Compound(kind, _) if kind.is_boolean()) {
            return Err(crate::Error::Type(format!(
                "unsupported operand type(s) for -: '{}' and '{}'",
                crate::order::class_name(rhs0),
                crate::order::class_name(&b),
            )));
        }
        let rhs = self.py_div(&self.py_sub(rhs0, &b)?, &m)?;
        let negative = matches!(m.as_number(), Some(n) if n.is_negative());
        let k2 = if negative { reversed(*k) } else { *k };
        self.relational(k2, &lhs, &rhs)
    }

    /// `e.as_coeff_Add(rational=True)`.
    pub(crate) fn as_coeff_add_rational(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            Node::Add(_) => {
                let args = crate::order::sympy_args(e);
                if matches!(
                    args[0].as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ) {
                    let rest = self
                        .add_unevaluated(args[1..].to_vec())
                        .expect("same context");
                    return (args[0].clone(), rest);
                }
                (self.zero(), e.clone())
            }
            Node::Number(Number::Integer(_) | Number::Rational(_)) => (e.clone(), self.zero()),
            _ => (self.zero(), e.clone()),
        }
    }

    /// `e.as_coeff_Mul(rational=True)`.
    pub(crate) fn as_coeff_mul_rational_(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            Node::Mul(_) => {
                let args = crate::order::sympy_args(e);
                if matches!(
                    args[0].as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ) {
                    let rest = self
                        .mul_unevaluated(args[1..].to_vec())
                        .expect("same context");
                    return (args[0].clone(), rest);
                }
                (self.one(), e.clone())
            }
            // Number.as_coeff_Mul includes zero: `(0, 1)`, unlike
            // Expr.as_coeff_Mul's default `(1, self)`.
            Node::Number(Number::Integer(_) | Number::Rational(_)) => (e.clone(), self.one()),
            _ => (self.one(), e.clone()),
        }
    }

    /// `_piecewise_collapse_arguments(args)`.
    fn piecewise_collapse(&self, args: &[(Expr, Expr)]) -> Result<Vec<(Expr, Expr)>> {
        let mut newargs: Vec<(Expr, Expr)> = vec![];
        let mut current: Vec<Expr> = vec![];
        let contains = |set: &Vec<Expr>, c: &Expr| set.contains(c);
        for (expr0, cond0) in args {
            let mut cond = self.replace_relationals(cond0)?;
            let mut expr = expr0.clone();
            if let Node::Func(Func::Piecewise, inner) = expr.node() {
                let inner = inner.clone();
                let mut unmatching: Vec<(Expr, Expr)> = vec![];
                for p in inner.iter() {
                    let (e, c) = pair(p).expect("pairs");
                    if contains(&current, c) {
                        continue;
                    }
                    if *c == cond {
                        if !is_true(c) {
                            expr = if unmatching.is_empty() {
                                e.clone()
                            } else {
                                let mut v = unmatching.clone();
                                v.push((e.clone(), c.clone()));
                                self.piecewise(v, true)
                            };
                        }
                        break;
                    }
                    unmatching.push((e.clone(), c.clone()));
                }
            }
            let mut probes = vec![cond.clone()];
            if let Node::Compound(Compound::And, a) = cond.node() {
                probes.extend(a.iter().cloned());
            }
            if probes.iter().any(|i| contains(&current, i)) {
                continue;
            }
            if let Node::Compound(Compound::And, a) = cond.node() {
                let a = a.clone();
                let mut nonredundant = vec![];
                let mut falsified = false;
                for c in a.iter() {
                    if let Node::Compound(k, _) = c.node()
                        && k.is_relational()
                    {
                        let neg = self.rel_negated(c).expect("relational");
                        if contains(&current, &self.rel_canonical(&neg)?) {
                            continue;
                        }
                        if matches!(k, Compound::StrictLessThan | Compound::StrictGreaterThan) {
                            let weak = self.rel_weak(c);
                            if contains(&current, &weak) {
                                cond = self.boolean(false);
                                falsified = true;
                                break;
                            }
                        }
                    }
                    nonredundant.push(c.clone());
                }
                if !falsified {
                    cond = self.and_or(true, nonredundant)?;
                }
            } else if let Node::Compound(k, _) = cond.node()
                && k.is_relational()
            {
                let neg = self.rel_negated(&cond).expect("relational");
                if contains(&current, &self.rel_canonical(&neg)?) {
                    cond = self.boolean(true);
                }
            }
            if !current.contains(&cond) {
                current.push(cond.clone());
            }
            if let Some(last) = newargs.last_mut() {
                if last.0 == expr {
                    let mut orcond = self.and_or(false, vec![cond.clone(), last.1.clone()])?;
                    if matches!(
                        orcond.node(),
                        Node::Compound(Compound::And | Compound::Or, _)
                    ) {
                        orcond = self.distribute_and_over_or(&orcond)?;
                    }
                    *last = (expr, orcond);
                    continue;
                } else if last.1 == cond {
                    continue;
                }
            }
            newargs.push((expr, cond));
        }
        Ok(newargs)
    }

    /// `r.weak`: `<` as `<=` and `>` as `>=`.
    fn rel_weak(&self, r: &Expr) -> Expr {
        let Node::Compound(k, a) = r.node() else {
            return r.clone();
        };
        let k = match k {
            Compound::StrictLessThan => Compound::LessThan,
            Compound::StrictGreaterThan => Compound::GreaterThan,
            k => *k,
        };
        self.intern(Node::Compound(k, a.clone()))
    }

    /// `Piecewise((f(e), c) for e, c in pw.args)`.
    pub(crate) fn piecewise_map(&self, pw: &Expr, f: impl Fn(&Expr) -> Expr) -> Expr {
        let pairs = pw
            .args()
            .iter()
            .map(|p| {
                let (e, c) = pair(p).expect("pairs");
                (f(e), c.clone())
            })
            .collect();
        self.piecewise(pairs, true)
    }
}

fn reversed(k: Compound) -> Compound {
    match k {
        Compound::StrictLessThan => Compound::StrictGreaterThan,
        Compound::StrictGreaterThan => Compound::StrictLessThan,
        Compound::LessThan => Compound::GreaterThan,
        Compound::GreaterThan => Compound::LessThan,
        k => k,
    }
}
