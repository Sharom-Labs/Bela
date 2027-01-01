use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// The most systems that `reduce_inequalities` takes its conditions apart into.
const ALTERNATIVES: usize = 256;

/// The systems of plain relations of which one has to hold, where there is an
/// `And` or `Or` among the conditions.
fn alternatives(conditions: &[Expr]) -> Option<Vec<Vec<Expr>>> {
    let parts = |e: &Expr, kind: Compound| match e.node() {
        Node::Compound(k, _) if *k == kind => Some(sympy_args(e)),
        _ => None,
    };
    let at = conditions
        .iter()
        .position(|e| parts(e, Compound::And).or(parts(e, Compound::Or)).is_some())?;
    let mut systems = vec![conditions.to_vec()];
    let mut next = Some((0, at));
    while let Some((i, at)) = next {
        let mut system = systems.swap_remove(i);
        let nested = system.remove(at);
        if let Some(all) = parts(&nested, Compound::And) {
            system.splice(at..at, all);
            systems.push(system);
        } else {
            for one in parts(&nested, Compound::Or)? {
                let mut with = system.clone();
                with.insert(at, one);
                systems.push(with);
            }
        }
        if systems.len() > ALTERNATIVES {
            return None;
        }
        next = systems.iter().enumerate().find_map(|(i, system)| {
            let nested = |e: &Expr| parts(e, Compound::And).or(parts(e, Compound::Or)).is_some();
            Some((i, system.iter().position(nested)?))
        });
    }
    Some(systems)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait InequalitiesReductionContext {
    /// `reduce_inequalities(inequalities, symbols)`.
    fn reduce_inequalities(&self, inequalities: &[Expr], symbols: &[Expr]) -> Result<Expr>;
}

impl InequalitiesReductionContext for crate::Context {
    fn reduce_inequalities(&self, inequalities: &[Expr], symbols: &[Expr]) -> Result<Expr> {
        crate::install();
        if let Some(alternatives) = alternatives(inequalities) {
            let reduced = alternatives
                .iter()
                .map(|all| self.reduce_inequalities(all, symbols))
                .collect::<Result<Vec<_>>>()?;
            return self.and_or(false, reduced);
        }
        let mut gens: Vec<Expr> = vec![];
        for i in inequalities {
            let mut f: Vec<Expr> = self.free_symbols(i).into_iter().collect();
            crate::order::ordered(&mut f);
            for s in f {
                if !gens.contains(&s) {
                    gens.push(s);
                }
            }
        }
        let syms: Vec<Expr> = if symbols.is_empty() {
            gens.clone()
        } else {
            symbols
                .iter()
                .filter(|s| gens.contains(s))
                .cloned()
                .collect()
        };
        if syms.iter().any(|s| facts(s).extended_real() == Some(false)) {
            return Err(Error::Type(filldedent(
                "inequalities cannot contain symbols that are not real.",
            )));
        }
        let mut recast = ExprMap::default();
        let mut back = ExprMap::default();
        for g in &gens {
            if facts(g).extended_real().is_none() {
                let name = match g.node() {
                    Node::Symbol(s) => s.name().to_string(),
                    _ => continue,
                };
                let d = self.dummy(Some(&name), &[(Fact::ExtendedReal, true)], None)?;
                recast.insert(g.clone(), d.clone());
                back.insert(d, g.clone());
            }
        }
        let ineqs: Vec<Expr> = inequalities
            .iter()
            .map(|i| self.xreplace_r(i, &recast))
            .collect::<Result<_>>()?;
        let syms: Vec<Expr> = syms.iter().map(|s| self.xreplace_one(s, &recast)).collect();
        let mut keep = vec![];
        let mut poles = Vec::new();
        for (raw, i) in inequalities.iter().zip(ineqs) {
            let i = match rel_parts(&i) {
                Some((k, l, r)) => self.relational(k, &self.py_sub(&l, &r)?, &self.zero())?,
                None if is_true(&i) || is_false(&i) => i,
                // `1 in (True, False)` and `1 == True` in Python
                None if i.is_one()
                    && matches!(i.as_number(), Some(crate::number::Number::Integer(_))) =>
                {
                    self.boolean(true)
                }
                None if i.is_zero()
                    && matches!(i.as_number(), Some(crate::number::Number::Integer(_))) =>
                {
                    self.boolean(false)
                }
                None if crate::build::logic::is_boolean(&i)
                    && !matches!(i.node(), Node::Symbol(_)) =>
                {
                    return Err(Error::NotImplemented(format!(
                        "could not reduce the condition {raw}"
                    )));
                }
                None => self.relational(Compound::Equality, &i, &self.zero())?,
            };
            if is_false(&i) {
                return Ok(self.boolean(false));
            }
            if let Some((_, left, right)) = rel_parts(raw) {
                for original in &gens {
                    let sides = [left.clone(), right.clone()];
                    let found = if is_true(&i) {
                        poles_of(self, &sides, original)?
                    } else {
                        self.strict_rational_poles(&sides, original)
                    };
                    for pole in found {
                        let entry = (
                            self.xreplace_one(original, &recast),
                            self.xreplace_one(&pole, &recast),
                        );
                        if !poles.contains(&entry) {
                            poles.push(entry);
                        }
                    }
                }
            }
            if is_true(&i) {
                continue;
            }
            let Some((_, l, _)) = rel_parts(&i) else {
                return Err(Error::Unsupported(format!("reduce_inequalities of {i}")));
            };
            if crate::assume::is_number(&l) {
                return Err(Error::NotImplemented(format!(
                    "could not determine truth value of {i}"
                )));
            }
            keep.push(i);
        }
        let rv = self.reduce_inequalities_(&keep, &syms)?;
        // Preserve the original answer (including its exact representation)
        // when each pole already lies outside it. Guard any remaining pole,
        // including when membership is undecidable.
        let mut conditions = vec![rv.clone()];
        for (gv, pole) in poles {
            if is_false(&rv) {
                break;
            }
            let roots = self.reduce_rational_inequalities(
                &[vec![RatItem::Pair(pole.clone(), "==".into())]],
                &gv,
                false,
            );
            let excluded = roots
                .ok()
                .and_then(|r| self.set_elements(&r).ok())
                .is_some_and(|rs| {
                    rs.iter()
                        .all(|r| self.subs(&rv, &gv, r).is_ok_and(|v| is_false(&v)))
                });
            if !excluded {
                conditions.push(self.relational(Compound::Unequality, &pole, &self.zero())?);
            }
        }
        let rv = if conditions.len() == 1 {
            rv
        } else {
            self.and_or(true, conditions)?
        };
        self.xreplace_r(&rv, &back)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait InequalitiesReductionContextInternal {
    /// `_reduce_inequalities(inequalities, symbols)`.
    fn reduce_inequalities_(&self, inequalities: &[Expr], symbols: &[Expr]) -> Result<Expr>;
}

impl InequalitiesReductionContextInternal for crate::Context {
    fn reduce_inequalities_(&self, inequalities: &[Expr], symbols: &[Expr]) -> Result<Expr> {
        let mut poly_part: Vec<(Expr, Vec<RatItem>)> = vec![];
        let mut abs_part: Vec<(Expr, Vec<(Expr, String)>)> = vec![];
        let mut other = vec![];
        for ineq in inequalities {
            let (k, expr, _) = rel_parts(ineq).expect("relational");
            let rel = rel_op(k).to_string();
            let mut gens: Vec<Expr> = vec![];
            for n in post_order(std::slice::from_ref(&expr)) {
                if matches!(n.node(), Node::Symbol(_)) && !gens.contains(&n) {
                    gens.push(n);
                }
            }
            let gv = if gens.len() == 1 {
                gens.pop().unwrap()
            } else {
                let free = self.free_symbols(&expr);
                let common: Vec<&Expr> = symbols.iter().filter(|s| free.contains(*s)).collect();
                if common.len() == 1 {
                    let gv = common[0].clone();
                    let r = self.relational(k, &expr, &self.zero())?;
                    other.push(self.solve_inequality_(&r, &gv, false)?);
                    continue;
                }
                return Err(Error::NotImplemented(filldedent(
                    "inequality has more than one symbol of interest.",
                )));
            };
            if self.is_polynomial_in(&expr, &gv) {
                let item = RatItem::Pair(expr.clone(), rel);
                match poly_part.iter_mut().find(|(g, _)| *g == gv) {
                    Some(slot) => slot.1.push(item),
                    None => poly_part.push((gv, vec![item])),
                }
                continue;
            }
            let mut components = vec![];
            for u in post_order(std::slice::from_ref(&expr)) {
                if !has(&u, &gv) {
                    continue;
                }
                let is_fn = matches!(u.node(), Node::Func(..) | Node::Apply(..))
                    || matches!(u.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)));
                let bad_pow = matches!(u.node(), Node::Pow([_, n]) if !matches!(n.as_number(), Some(crate::number::Number::Integer(_))));
                if is_fn || bad_pow {
                    components.push(u);
                }
            }
            let all_abs = components
                .iter()
                .all(|c| matches!(c.node(), Node::Func(Func::Abs, _)));
            if !components.is_empty() && all_abs {
                match abs_part.iter_mut().find(|(g, _)| *g == gv) {
                    Some(slot) => slot.1.push((expr.clone(), rel)),
                    None => abs_part.push((gv, vec![(expr.clone(), rel)])),
                }
            } else {
                let r = self.relational(k, &expr, &self.zero())?;
                other.push(self.solve_inequality_(&r, &gv, false)?);
            }
        }
        let mut all = vec![];
        for (gv, exprs) in &poly_part {
            all.push(self.reduce_rational_inequalities(std::slice::from_ref(exprs), gv, true)?);
        }
        for (gv, exprs) in &abs_part {
            all.push(self.reduce_abs_inequalities(exprs, gv)?);
        }
        all.extend(other);
        self.and_or(true, all)
    }
}
