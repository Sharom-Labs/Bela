//! The proof-producing `ask` surface. Plain `ask` never enters this module.

pub(crate) mod codec;
mod resolution;

use crate::ask::AskContext as _;
use crate::native::affine::justification as affine;
use crate::prelude::CnfContext as _;
use bela_core::{Compound, Context, Expr, Node, Result, Special};

/// The source of a premise, independent of how many clauses it lowers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Declared {
        symbol: Expr,
        predicate: &'static str,
    },
    Local,
    Scope {
        index: usize,
    },
}

#[derive(Clone, Debug)]
pub struct Premise {
    pub fact: Expr,
    pub origin: Origin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    HandlerOnly,
    Underdetermined,
    Unsupported,
    Budget,
}

#[derive(Debug)]
pub enum Justified {
    Proved {
        answer: bool,
        justification: Justification,
    },
    Inconsistent {
        justification: Justification,
    },
    Unjustified {
        dialect_answer: Option<bool>,
        reason: Reason,
    },
}

/// A checked refutation, bound to this query and the full set of premises.
/// `answer == None` means the premises themselves were refuted.
#[derive(Debug)]
pub struct Justification {
    pub(crate) query: Expr,
    pub(crate) premises: Vec<Premise>,
    pub(crate) answer: Option<bool>,
    pub(crate) core: Vec<usize>,
    pub(crate) minimal: bool,
    pub(crate) proof: Proof,
}

#[derive(Debug)]
pub(crate) enum Proof {
    Resolution(resolution::Proof),
    Farkas(affine::Certificate),
}

impl Justification {
    pub fn query(&self) -> &Expr {
        &self.query
    }
    pub fn premises(&self) -> &[Premise] {
        &self.premises
    }
    pub fn answer(&self) -> Option<bool> {
        self.answer
    }
    pub fn core(&self) -> &[usize] {
        &self.core
    }
    /// Whether deleting any core premise has a checked countermodel.
    /// The sign prover uses finite-real witnesses only. It cannot certify
    /// minimality for a nonempty core proving positive `Q.real` or
    /// `Q.complex` membership: those witnesses all satisfy membership.
    pub fn minimal(&self) -> bool {
        self.minimal
    }

    /// Independently check the proof, assumptions, witness, and any claim of minimality.
    pub fn replay(&self) -> bool {
        match &self.proof {
            Proof::Resolution(proof) => proof.replay(
                &self.query,
                &self.premises,
                self.answer,
                &self.core,
                self.minimal,
            ),
            Proof::Farkas(proof) => proof.replay(
                &self.query,
                &self.premises,
                self.answer,
                &self.core,
                self.minimal,
            ),
        }
    }
}

const PREMISES: usize = 24;
const TREE_NODES: usize = 128;
const CNF_ROWS: usize = 96;

// Check the distribution bound before asking the shared CNF front end to
// materialize it. Charge both polarities because ask checks consistency.
fn cnf_bound(expr: &Expr) -> Option<[usize; 2]> {
    let Node::Compound(op, children) = expr.node() else {
        return Some([1, 1]);
    };
    match op {
        Compound::Not => {
            let [yes, no] = cnf_bound(children.first()?)?;
            Some([no, yes])
        }
        Compound::And | Compound::Or => {
            let axis = usize::from(*op == Compound::Or);
            let mut sizes = [0, 0];
            sizes[1 - axis] = 1;
            for child in children.iter() {
                let shape = cnf_bound(child)?;
                sizes[axis] += shape[axis];
                sizes[1 - axis] *= shape[1 - axis];
                if sizes.iter().any(|&n| n > CNF_ROWS) {
                    return None;
                }
            }
            Some(sizes)
        }
        Compound::Implies
        | Compound::Equivalent
        | Compound::ITE
        | Compound::Xor
        | Compound::Xnor
        | Compound::Nand
        | Compound::Nor => None,
        _ => Some([1, 1]),
    }
}

/// Share the dialect's Boolean translation on each admitted premise, keeping
/// the source attached before CNF distribution. Only the justified path pays
/// for tagging or proof construction.
fn clauses(ctx: &Context, premise: &Premise) -> Result<crate::cnf::Cnf> {
    ctx.assume_cnf(&premise.fact)
}

fn append(premises: &mut Vec<Premise>, fact: &Expr, origin: Origin) {
    match fact.node() {
        Node::Special(Special::True) => (),
        Node::Compound(Compound::And, args) => {
            for item in args.iter() {
                append(premises, item, origin.clone());
            }
        }
        _ => premises.push(Premise {
            fact: fact.clone(),
            origin,
        }),
    }
}

fn admitted_size<'a>(roots: impl IntoIterator<Item = &'a Expr>) -> bool {
    let mut remaining = TREE_NODES;
    for root in roots {
        let mut todo = vec![(root, 0)];
        while let Some((expr, depth)) = todo.pop() {
            let Some(rest) = remaining.checked_sub(1) else {
                return false;
            };
            remaining = rest;
            if depth > 12 || expr.args().len() + todo.len() > remaining {
                return false;
            }
            todo.extend(expr.args().iter().map(|arg| (arg, depth + 1)));
        }
    }
    true
}

/// Ask the usual question and try to certify the answer without trusting
/// the dialect solver or predicate handlers. `context` holds scoped premises;
/// `global` is the ambient context used by handlers for nested dialect asks.
pub fn ask_justified(
    ctx: &Context,
    query: &Expr,
    assumptions: &Expr,
    context: &[Expr],
    global: &[Expr],
) -> Result<Justified> {
    let undecided = |dialect_answer, reason| {
        Ok(Justified::Unjustified {
            dialect_answer,
            reason,
        })
    };
    let Some(premises) = request_premises(ctx, query, assumptions, context, global)? else {
        return undecided(None, Reason::Budget);
    };
    let proof = resolution::prove(query, &mut premises.clone())
        .or_else(|reason| affine::prove(query, premises).ok_or(reason));
    let dialect = match ctx.ask(query, assumptions, context, global) {
        Ok(answer) => answer,
        Err(bela_core::Error::InvalidArgument(_)) if matches!(&proof, Ok(p) if p.answer.is_none()) => {
            None
        }
        Err(bela_core::Error::InvalidArgument(_)) => return undecided(None, Reason::Unsupported),
        Err(err) => return Err(err),
    };
    let proof = match proof {
        Ok(proof) => proof,
        Err(reason) => {
            return undecided(
                dialect,
                if dialect.is_some() {
                    Reason::HandlerOnly
                } else {
                    reason
                },
            );
        }
    };
    if let (Some(dialect), Some(checked)) = (dialect, proof.answer) {
        if dialect != checked {
            return Err(bela_core::Error::Unsupported(
                "checked proof contradicts the dialect answer".into(),
            ));
        }
    }
    if !proof.replay() {
        return Err(bela_core::Error::Unsupported(
            "assumption proof failed replay".into(),
        ));
    }
    Ok(match proof.answer {
        Some(answer) => Justified::Proved {
            answer,
            justification: proof,
        },
        None => Justified::Inconsistent {
            justification: proof,
        },
    })
}

fn request_premises(
    ctx: &Context,
    query: &Expr,
    assumptions: &Expr,
    context: &[Expr],
    global: &[Expr],
) -> Result<Option<Vec<Premise>>> {
    use bela_core::{
        Error,
        kind::{Kind, kind},
        predicate::as_predicate,
    };
    let mut roots = [query, assumptions]
        .into_iter()
        .chain(context)
        .chain(global);
    ctx.check_all(roots.clone())?;
    for expr in [query, assumptions].into_iter().chain(context) {
        if as_predicate(expr).is_some() || kind(expr) != Kind::Boolean {
            return Err(Error::Type(
                "expected a logical query and assumptions".into(),
            ));
        }
    }
    if !admitted_size(roots.clone()) || roots.any(|expr| cnf_bound(expr).is_none()) {
        return Ok(None);
    }
    let mut premises = Vec::new();
    append(&mut premises, assumptions, Origin::Local);
    for (index, fact) in context.iter().enumerate() {
        append(&mut premises, fact, Origin::Scope { index });
    }
    Ok((premises.len() <= PREMISES).then_some(premises))
}

#[cfg(test)]
mod tests;
