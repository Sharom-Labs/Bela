//! `convert_array_to_indexed` (`from_array_to_indexed.py`): an array
//! expression written out in indices, contractions as sums over dummies.
#[allow(unused_imports)]
use crate::prelude::*;

use super::shape::{get_rank, get_shape, rank};
use super::utils::{Pos, apply_permutation_to_list, cumulative, diagonal_push_down};
use super::{ArrClass as A, class, elements};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func};

/// The scalar-wrapper visitor's mathematical leaf policy. Exposed for the
/// shared, callback-aware visitor without duplicating coefficient rules.
pub fn plain_scalar_operand(e: &Expr) -> Result<bool> {
    super::coefficients::plain_scalar(e)
}

/// `_ConvertArrayToIndexed`: numbers the dummies of the sums.
struct Converter {
    count_dummies: usize,
}

/// `convert_array_to_indexed(expr, indices)`.
pub fn convert_array_to_indexed(e: &Expr, indices: Vec<Expr>) -> Result<Expr> {
    Converter { count_dummies: 0 }.convert(e, indices)
}

impl Converter {
    fn convert(&mut self, e: &Expr, indices: Vec<Expr>) -> Result<Expr> {
        let ctx = e.context();
        let contains_array = super::utils::contains_array_operation;
        match class(e) {
            Some(A::ArrayTensorProduct) => {
                let ranks = e.args().iter().map(rank).collect::<Result<Vec<_>>>()?;
                let cum = cumulative(&ranks);
                let mut factors = vec![];
                for (i, a) in e.args().iter().enumerate() {
                    let lo = cum[i].min(indices.len());
                    let hi = cum[i + 1].min(indices.len());
                    factors.push(self.convert(a, indices[lo..hi].to_vec())?);
                }
                ctx.mul(factors)
            }
            Some(A::ArrayContraction) => {
                let inner = &e.args()[0];
                let mut new: Vec<Option<Expr>> = vec![None; rank(inner)?];
                let mut limits = vec![];
                let bottom = get_shape(inner)?
                    .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
                for g in super::groups(e)? {
                    let d = ctx.dummy(Some(&format!("d{}", self.count_dummies)), &[], None)?;
                    self.count_dummies += 1;
                    let dim = bottom[g[0]].clone();
                    limits.push(ctx.tuple(&[d.clone(), ctx.zero(), ctx.sub(&dim, &ctx.one())?])?);
                    for i in g {
                        new[i] = Some(d.clone());
                    }
                }
                let mut j = 0;
                for slot in new.iter_mut() {
                    if slot.is_none() {
                        *slot = Some(
                            indices
                                .get(j)
                                .cloned()
                                .ok_or_else(|| Error::Index("list index out of range".into()))?,
                        );
                        j += 1;
                    }
                }
                let body = self.convert(inner, new.into_iter().flatten().collect())?;
                ctx.limits_new(Compound::Sum, &body, &limits, 1)
            }
            Some(A::ArrayDiagonal) => {
                let inner = &e.args()[0];
                let mut new: Vec<Option<Expr>> = vec![None; rank(inner)?];
                let pos = diagonal_push_down(
                    &super::groups(e)?,
                    &(0..indices.len()).collect::<Vec<_>>(),
                    rank(inner)?,
                );
                for (p, index) in pos.into_iter().zip(indices) {
                    match p {
                        Some(Pos::Group(g)) => {
                            for j in g {
                                new[j] = Some(index.clone());
                            }
                        }
                        Some(Pos::Axis(a)) => new[a] = Some(index),
                        None => {
                            return Err(Error::Type(
                                "list indices must be integers or slices, not NoneType".into(),
                            ));
                        }
                    }
                }
                let new = new
                    .into_iter()
                    .map(|x| x.ok_or_else(|| Error::Type("None index".into())))
                    .collect::<Result<Vec<_>>>()?;
                self.convert(inner, new)
            }
            Some(A::PermuteDims) => {
                let p = super::perm::af_of(&e.args()[1])?;
                let permuted = apply_permutation_to_list(&p, &indices)
                    .into_iter()
                    .map(|x| x.ok_or_else(|| Error::Type("None index".into())))
                    .collect::<Result<Vec<_>>>()?;
                self.convert(&e.args()[0], permuted)
            }
            Some(A::ArrayAdd) => {
                let terms = e
                    .args()
                    .iter()
                    .map(|a| self.convert(a, indices.clone()))
                    .collect::<Result<Vec<_>>>()?;
                ctx.add(terms)
            }
            Some(A::ArraySymbol | A::ZeroArray | A::OneArray) => elements::getitem(e, indices),
            Some(A::ArrayElementwiseApplyFunc) => {
                let inner = self.convert(&e.args()[1], indices)?;
                bela_matrices::expressions::applyfunc::apply(&e.args()[0], &inner)
            }
            Some(A::Reshape) => self.reshape(&ctx, e, indices),
            _ if matches!(e.node(), crate::expr::Node::Mul(_))
                && contains_array(e)
                && e.args()
                    .iter()
                    .map(get_rank)
                    .collect::<Result<Vec<_>>>()?
                    .iter()
                    .all(|rank| *rank == 0) =>
            {
                let factors = crate::order::sympy_args(e)
                    .iter()
                    .map(|factor| {
                        if !contains_array(factor) && super::coefficients::plain_scalar(factor)? {
                            Ok(factor.clone())
                        } else {
                            self.convert(factor, indices.clone())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                ctx.mul(factors)
            }
            _ if matches!(e.node(), crate::expr::Node::Pow(_))
                && contains_array(e)
                && get_rank(&e.args()[0])? == 0
                && get_rank(&e.args()[1])? == 0 =>
            {
                let base = if contains_array(&e.args()[0]) {
                    self.convert(&e.args()[0], indices.clone())?
                } else {
                    e.args()[0].clone()
                };
                let exponent = if !contains_array(&e.args()[1])
                    && super::coefficients::plain_scalar(&e.args()[1])?
                {
                    e.args()[1].clone()
                } else {
                    self.convert(&e.args()[1], indices)?
                };
                ctx.pow(&base, &exponent)
            }
            _ if matches!(e.node(), crate::expr::Node::Add(_)) => {
                let terms = crate::order::sympy_args(e)
                    .iter()
                    .map(|term| {
                        if !contains_array(term) && super::coefficients::plain_scalar(term)? {
                            Ok(term.clone())
                        } else {
                            self.convert(term, indices.clone())
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;
                ctx.add(terms)
            }
            _ => elements::array_element(&ctx, e, indices),
        }
    }

    fn reshape(&mut self, ctx: &Context, e: &Expr, indices: Vec<Expr>) -> Result<Expr> {
        let up: Vec<Expr> = e.args()[1].args().to_vec();
        let down = get_shape(&e.args()[0])?.unwrap_or_default();
        let mut cumul = vec![ctx.one()];
        for s in up.iter().rev() {
            let last = cumul.last().unwrap().clone();
            cumul.push(ctx.mul([last, s.clone()])?);
        }
        let terms = indices
            .iter()
            .rev()
            .zip(&cumul)
            .map(|(i, s)| ctx.mul([i.clone(), s.clone()]))
            .collect::<Result<Vec<_>>>()?;
        let one_index = ctx.add(terms)?;
        let n = down.len();
        let mut dest: Vec<Expr> = vec![];
        let mut c = ctx.one();
        for (i, s) in down.iter().rev().enumerate() {
            let floor_div =
                |a: &Expr, b: &Expr| -> Result<Expr> { ctx.func(Func::Floor, &[ctx.div(a, b)?]) };
            let v = if c.is_one() {
                if i == n - 1 {
                    one_index.clone()
                } else {
                    ctx.func(Func::Mod, &[one_index.clone(), s.clone()])?
                }
            } else if i == n - 1 {
                floor_div(&one_index, &c)?
            } else {
                ctx.func(Func::Mod, &[floor_div(&one_index, &c)?, s.clone()])?
            };
            dest.push(v);
            c = ctx.mul([c, s.clone()])?;
        }
        dest.reverse();
        let _ = get_rank(e)?;
        self.convert(&e.args()[0], dest)
    }
}
