//! Native term and factor decomposition. The recombination operation is
//! fixed by the caller, not inferred from the expression's leading head.
use crate::separatevars::SeparatevarsContext;
use crate::{
    Expr, Node, Result,
    assume::{commutes, facts},
};

#[derive(Clone, Copy)]
pub enum Operation {
    Add,
    Mul,
}

impl Operation {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Mul => "Mul",
        }
    }
}

pub fn split(e: &Expr, symbols: &[Expr], operation: Operation) -> Result<(Expr, Expr)> {
    let c = e.context();
    c.check_all(symbols.iter())?;
    if symbols
        .iter()
        .any(|symbol| !matches!(symbol.node(), Node::Symbol(_)))
    {
        return Err(crate::Error::Type(
            "split dependencies must be symbols".into(),
        ));
    }
    if e.needs_host() {
        return Err(crate::Error::Unsupported(
            "cannot split a host-dependent expression in the native API".into(),
        ));
    }
    Ok(match (symbols.is_empty(), operation) {
        (_, Operation::Mul) if e.is_zero() => (c.zero(), c.one()),
        (true, Operation::Add) => c.as_coeff_add_number(e),
        (true, Operation::Mul) => c.as_coeff_mul_expr(e),
        (false, op) => c.as_independent(e, symbols, Some(matches!(op, Operation::Add))),
    })
}

/// Run the existing variable-separation stage using only its non-forced
/// transformations on a total algebraic shell. Do not cancel an original
/// pole, or split a principal power with a base not proved positive.
pub fn separate(e: &Expr) -> Result<Expr> {
    let c = e.context();
    if e.needs_host() || !commutes(e) || !separable_shell(e) {
        return Ok(e.clone());
    }
    c.separatevars(e, false)
}

fn separable_shell(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .all(|n| match n.node() {
            Node::Number(n) => n.is_exact(),
            Node::Symbol(_) | Node::Add(_) | Node::Mul(_) => true,
            Node::Pow([base, exponent]) => {
                exponent
                    .as_number()
                    .and_then(|n| n.as_integer())
                    .is_some_and(|n| !n.is_negative())
                    || (facts(base).positive() == Some(true)
                        && facts(exponent).real() == Some(true))
            }
            _ => false,
        })
}
