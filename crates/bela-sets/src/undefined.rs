//! Where an expression has no value: at the zeros of what it divides by.
use crate::assume::{Fact, ask};
use crate::expr::{Compound, Func, Node};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::has;
use crate::{Context, Expr, Result};

/// What must not be zero for `f` to be defined, and whether that is all.
pub fn divisors(c: &Context, f: &Expr, symbol: &Expr) -> Result<(Vec<Expr>, bool)> {
    let (mut out, mut all): (Vec<Expr>, bool) = (vec![], true);
    let mut stack = vec![f.clone()];
    while let Some(e) = stack.pop() {
        if !has(&e, symbol) {
            continue;
        }
        match e.node() {
            // A piece may be undefined where another one counts.
            Node::Func(Func::Piecewise, _) => continue,
            Node::Add(_)
            | Node::Mul(_)
            | Node::Pow(_)
            | Node::Func(..)
            | Node::Compound(Compound::Equality, _) => stack.extend(e.args().iter().cloned()),
            _ => continue,
        }
        let divisor = match e.node() {
            Node::Pow([base, exponent]) if has(base, symbol) => {
                match ask(exponent, Fact::Negative) {
                    Some(true) => base.clone(),
                    _ => continue,
                }
            }
            Node::Func(g, a) => match g {
                Func::Tan | Func::Sec => c.func(Func::Cos, std::slice::from_ref(&a[0]))?,
                Func::Cot | Func::Csc => c.func(Func::Sin, std::slice::from_ref(&a[0]))?,
                Func::Tanh | Func::Sech => c.func(Func::Cosh, std::slice::from_ref(&a[0]))?,
                Func::Coth | Func::Csch => c.func(Func::Sinh, std::slice::from_ref(&a[0]))?,
                Func::Log | Func::Asech | Func::Acsch => a[0].clone(),
                Func::Atanh | Func::Acoth => c.sub(&c.pow(&a[0], &c.int(2))?, &c.one())?,
                Func::Atan | Func::Acot => c.add([c.pow(&a[0], &c.int(2))?, c.one()])?,
                Func::Gamma
                | Func::LogGamma
                | Func::Polygamma
                | Func::Digamma
                | Func::Trigamma
                | Func::Multigamma
                | Func::Lowergamma
                | Func::Uppergamma
                | Func::Zeta
                | Func::Beta => {
                    all = false;
                    continue;
                }
                _ => continue,
            },
            _ => continue,
        };
        if has(&divisor, symbol) && !out.contains(&divisor) {
            out.push(divisor);
        }
    }
    Ok((out, all))
}
