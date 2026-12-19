//! PR #30540: preserve denominator restrictions on completed solution branches.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::substitution::Sol;
use crate::assume::{facts, is_number};
use crate::build::logic::is_expr;
use crate::error::Result;
use crate::expr::{Compound, Expr};
use crate::set_node::is_set;

#[derive(Clone)]
pub(crate) struct Restrictions {
    pub complements: Sol,
    pub conditions: Vec<Expr>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NonlinsolveExclusionsContextInternal {
    fn nonlinear_exclusions(
        &self,
        branch: &Sol,
        exclude: &[Expr],
        symbols: &[Expr],
    ) -> Result<Option<Restrictions>>;
    fn nonlinear_branch_set(
        &self,
        branch: &Sol,
        symbols: &[Expr],
        intersections: &Sol,
        restrictions: &Restrictions,
    ) -> Result<Expr>;
}

impl NonlinsolveExclusionsContextInternal for crate::Context {
    fn nonlinear_exclusions(
        &self,
        branch: &Sol,
        exclude: &[Expr],
        symbols: &[Expr],
    ) -> Result<Option<Restrictions>> {
        let scalar: Sol = branch.iter().filter(|(_, v)| is_expr(v)).cloned().collect();
        let set_symbols: Vec<_> = branch
            .iter()
            .filter(|(_, v)| !is_expr(v))
            .map(|(s, _)| s)
            .collect();
        let mut result = Restrictions {
            complements: vec![],
            conditions: vec![],
        };
        for denominator in exclude {
            let transformed = self.cancel(&self.subs_dict(denominator, &scalar)?, &[])?;
            match facts(&transformed).zero() {
                Some(true) => return Ok(None),
                Some(false) => continue,
                None => {}
            }
            let free = self.free_symbols(&transformed);
            let unresolved: Vec<_> = symbols.iter().filter(|s| free.contains(*s)).collect();
            if unresolved.len() == 1 && !set_symbols.iter().any(|s| free.contains(*s)) {
                let parameter = unresolved[0];
                let value = branch
                    .iter()
                    .find(|(s, _)| s == parameter)
                    .map(|(_, v)| v)
                    .unwrap_or(parameter);
                if value == parameter {
                    let domain = if facts(parameter).real() == Some(true) {
                        self.reals()
                    } else {
                        self.complexes()
                    };
                    let forbidden = self.solveset(&transformed, parameter, &domain)?;
                    if !crate::util::has_where(&forbidden, |e| {
                        matches!(e.node(), crate::Node::Compound(Compound::ConditionSet, _))
                    }) {
                        if let Some((_, existing)) =
                            result.complements.iter_mut().find(|(s, _)| s == parameter)
                        {
                            *existing = self.union2(existing, &forbidden)?;
                        } else {
                            result.complements.push((parameter.clone(), forbidden));
                        }
                        continue;
                    }
                }
            }
            result.conditions.push(self.relational(
                Compound::Unequality,
                &transformed,
                &self.zero(),
            )?);
        }
        Ok(Some(result))
    }
    fn nonlinear_branch_set(
        &self,
        branch: &Sol,
        symbols: &[Expr],
        intersections: &Sol,
        restrictions: &Restrictions,
    ) -> Result<Expr> {
        let mut relations = restrictions.conditions.clone();
        let mut values = vec![];
        for symbol in symbols {
            let value = branch
                .iter()
                .find(|(s, _)| s == symbol)
                .map(|(_, v)| v)
                .unwrap_or(symbol);
            values.push(value.clone());
            let restricted = if is_set(value) {
                relations.push(self.contains_new(symbol, value, true)?);
                symbol
            } else {
                if value != symbol {
                    relations.push(self.relational(Compound::Equality, symbol, value)?);
                }
                value
            };
            if let Some((_, set)) = intersections.iter().find(|(s, _)| s == symbol) {
                relations.push(self.set_contains(set, restricted)?);
            }
            if let Some((_, set)) = restrictions.complements.iter().find(|(s, _)| s == symbol) {
                relations.push(self.not(&self.set_contains(set, restricted)?)?);
            }
        }
        let mut domain = self.product_set(
            symbols
                .iter()
                .map(|s| {
                    if facts(s).real() == Some(true) {
                        self.reals()
                    } else {
                        self.complexes()
                    }
                })
                .collect(),
        )?;
        let mut condition = self.and_or(true, relations)?;
        if values.iter().all(|v| is_expr(v) && is_number(v)) {
            let point = self.finite_set(vec![self.tuple_(values.clone())], true)?;
            domain = self.set_intersection(vec![domain, point], true)?;
            let substitutions: Sol = symbols.iter().cloned().zip(values).collect();
            condition = self.subs_simultaneous_pairs(&condition, &substitutions)?;
        }
        self.condition_set(&self.tuple_(symbols.to_vec()), &condition, &domain)
    }
}
