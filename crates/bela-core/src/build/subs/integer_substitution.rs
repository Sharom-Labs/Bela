//! Repeated substitution of concrete integers into a small, hook-free DAG.

use super::{Context, Expr, Func, Integer, Node, Number, Result};
use crate::build::same_form;
use crate::hash::MixBuildHasher;
use crate::order::sympy_args_iter;
use std::collections::HashMap;

/// A prepared substitution for a plain symbol in a restricted arithmetic DAG.
/// Binders, units, host objects and overloaded operations use general `subs`.
pub struct IntegerSubstitution {
    steps: Vec<Step>,
    slots: Vec<Expr>,
    result: usize,
}

enum Step {
    Index,
    Constant(Expr),
    IndexPow(usize),
    Rebuild { original: Expr, inputs: Vec<usize> },
}

impl IntegerSubstitution {
    pub fn compile(expression: &Expr, index: &Expr) -> Option<Self> {
        if expression.needs_host()
            || expression.has_units()
            || expression.maybe_nc()
            || !matches!(index.node(), Node::Symbol(s) if s.subclass().is_none())
            || !index.args().is_empty()
        {
            return None;
        }
        let mut steps = Vec::new();
        let result = Self::plan(expression, index, &mut steps, &mut HashMap::default(), 0)?;
        Some(Self {
            slots: Vec::with_capacity(steps.len()),
            steps,
            result,
        })
    }

    fn plan(
        expression: &Expr,
        index: &Expr,
        steps: &mut Vec<Step>,
        seen: &mut HashMap<usize, usize, MixBuildHasher>,
        depth: usize,
    ) -> Option<usize> {
        if let Some(&slot) = seen.get(&expression.id()) {
            return Some(slot);
        }
        if depth >= 24 || steps.len() >= 256 {
            return None;
        }
        let constant = || Step::Constant(expression.clone());
        let step = match expression.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_) | Number::Float(_)) => constant(),
            Node::Symbol(s) if s.subclass().is_none() && expression.args().is_empty() => {
                if same_form(expression, index) {
                    Step::Index
                } else {
                    constant()
                }
            }
            // `_eval_subs` handles a matching power base before the normal
            // rebuild path. Preserve that evaluation/error boundary.
            Node::Pow([base, exponent]) if base == index => {
                Step::IndexPow(Self::plan(exponent, index, steps, seen, depth + 1)?)
            }
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(Func::Sin | Func::Cos, _) => {
                let inputs: Vec<_> = sympy_args_iter(expression)
                    .map(|arg| Self::plan(arg, index, steps, seen, depth + 1))
                    .collect::<Option<_>>()?;
                if inputs
                    .iter()
                    .all(|&i| matches!(steps[i], Step::Constant(_)))
                {
                    constant()
                } else {
                    Step::Rebuild {
                        original: expression.clone(),
                        inputs,
                    }
                }
            }
            _ => return None,
        };
        let slot = steps.len();
        steps.push(step);
        seen.insert(expression.id(), slot);
        Some(slot)
    }

    pub fn at(&mut self, context: &Context, value: Integer) -> Result<Expr> {
        let value = context.integer(value);
        self.slots.clear();
        for step in &self.steps {
            let expression = match step {
                Step::Index => value.clone(),
                Step::Constant(e) => e.clone(),
                Step::IndexPow(exponent) => context.pow_(&value, &self.slots[*exponent]),
                Step::Rebuild { original, inputs } => {
                    let mut hit = false;
                    let args = sympy_args_iter(original)
                        .zip(inputs)
                        .map(|(old, &slot)| {
                            let next = &self.slots[slot];
                            if same_form(old, next) {
                                old.clone()
                            } else {
                                hit = true;
                                next.clone()
                            }
                        })
                        .collect();
                    if hit {
                        context
                            .rebuild_substituted(original, args)
                            .map_err(crate::Error::through_cacheit)?
                    } else {
                        original.clone()
                    }
                }
            };
            self.slots.push(expression);
        }
        Ok(self.slots[self.result].clone())
    }
}
