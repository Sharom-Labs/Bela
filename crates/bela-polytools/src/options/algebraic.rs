//! `construct_domain(coeffs, extension=True)` for algebraic coefficients
//! (`_construct_algebraic`): the field of a primitive element of the
//! irrational parts, and each coefficient as its element.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use num_rational::BigRational;
use bela_polys::anp::{AlgDom, Anp};
use bela_polys::domain::{Coef, Dom};

use crate::Result;
use crate::expr::{Context, Expr, Node};
use crate::number::Number;
use crate::numberfields::AlgBase;

/// A coefficient as rationals, sums and products of the extension's
/// elements (`build_trees`).
enum Tree {
    Q(BigRational),
    Add(Vec<Tree>),
    Mul(Vec<Tree>),
    Ext(usize),
}

fn rational(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        Number::Integer(i) => Some(BigRational::from_integer(i.to_big())),
        Number::Rational(q) => Some(BigRational::new(q.numer().to_big(), q.denom().to_big())),
        _ => None,
    }
}

#[allow(clippy::only_used_in_recursion)]
fn build(c: &Context, e: &Expr, exts: &mut Vec<Expr>) -> Tree {
    if let Some(q) = rational(e) {
        return Tree::Q(q);
    }
    match e.node() {
        Node::Add(_) => Tree::Add(
            crate::order::sympy_args(e)
                .iter()
                .map(|a| build(c, a, exts))
                .collect(),
        ),
        Node::Mul(_) => Tree::Mul(
            crate::order::sympy_args(e)
                .iter()
                .map(|a| build(c, a, exts))
                .collect(),
        ),
        _ => {
            let i = match exts.iter().position(|x| x == e) {
                Some(i) => i,
                None => {
                    exts.push(e.clone());
                    exts.len() - 1
                }
            };
            Tree::Ext(i)
        }
    }
}

fn convert(t: &Tree, k: &AlgDom, reps: &[Anp]) -> Anp {
    match t {
        Tree::Q(q) => AlgDom::from_rat(q.clone()),
        Tree::Add(a) => a
            .iter()
            .fold(vec![], |acc, x| k.add(&acc, &convert(x, k, reps))),
        Tree::Mul(a) => a.iter().fold(
            AlgDom::from_rat(BigRational::from_integer(1.into())),
            |acc, x| k.mul(&acc, &convert(x, k, reps)),
        ),
        Tree::Ext(i) => reps[*i].clone(),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OptionsAlgebraicContextInternal {
    /// `_construct_algebraic(coeffs, opt)`.
    fn construct_algebraic(&self, coeffs: &[Expr]) -> Result<(Dom, Vec<Coef>)>;
}

impl OptionsAlgebraicContextInternal for crate::Context {
    fn construct_algebraic(&self, coeffs: &[Expr]) -> Result<(Dom, Vec<Coef>)> {
        let mut found = vec![];
        let trees: Vec<Tree> = coeffs.iter().map(|e| build(self, e, &mut found)).collect();
        // `exts = list(ordered(exts))`, the trees' indices remapped.
        let mut exts = found.clone();
        crate::order::ordered(&mut exts);
        let (g, span, h) = self.nf_primitive_element_ex(&exts)?;
        let root = self.nf_combination(&span, &exts);
        let a = self.algnum_new(AlgBase::Pair(g, root.clone()), None, None)?;
        let k = self.algnum_field_orig(&a, &[root]);
        let reps: Vec<Anp> = found
            .iter()
            .map(|e| {
                let i = exts.iter().position(|x| x == e).expect("an extension");
                h[i].clone()
            })
            .collect();
        let out = trees
            .iter()
            .map(|t| Coef::Alg(Arc::new(convert(t, &k, &reps))))
            .collect();
        Ok((Dom::Alg(k), out))
    }
}
