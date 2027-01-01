//! `MatrixSlice(parent, rowslice, colslice)` (`slice.py`), the slices
//! normalized to `Tuple(start, stop, step)`.

use super::{MatClass, is, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};

/// A slice bound as given: `None` stands for a missing one.
pub type Bound = Option<Expr>;

/// A Python index or slice into one dimension.
#[derive(Clone, Debug)]
pub enum Index {
    /// `i`
    Single(Expr),
    /// `start:stop:step`
    Slice(Bound, Bound, Bound),
}

fn is_true(ctx: &Context, k: Compound, a: &Expr, b: &Expr) -> Result<bool> {
    Ok(matches!(
        ctx.relational(k, a, b)?.node(),
        Node::Special(Special::True)
    ))
}

/// `normalize(i, parentsize)`: `(start, stop, step)`.
pub fn normalize(ctx: &Context, i: &Index, size: &Expr) -> Result<[Expr; 3]> {
    let zero = ctx.zero();
    let (start, stop, step) = match i {
        Index::Single(i) => {
            let i = if is_true(ctx, Compound::StrictLessThan, i, &zero)? {
                ctx.add_(vec![i.clone(), size.clone()])
            } else {
                i.clone()
            };
            let next = ctx.add_(vec![i.clone(), ctx.one()]);
            (Some(i), Some(next), Some(ctx.one()))
        }
        Index::Slice(a, b, c) => (a.clone(), b.clone(), c.clone()),
    };
    let falsy = |x: &Option<Expr>| x.as_ref().is_none_or(Expr::is_zero);
    let mut start = if falsy(&start) {
        zero.clone()
    } else {
        start.unwrap()
    };
    let mut stop = stop.unwrap_or_else(|| size.clone());
    if is_true(ctx, Compound::StrictLessThan, &start, &zero)? {
        start = ctx.add_(vec![start, size.clone()]);
    }
    if is_true(ctx, Compound::StrictLessThan, &stop, &zero)? {
        stop = ctx.add_(vec![stop, size.clone()]);
    }
    let step = if falsy(&step) {
        ctx.one()
    } else {
        step.unwrap()
    };
    let span = ctx.mul_(vec![ctx.sub_(&stop, &start), step.clone()]);
    if is_true(ctx, Compound::StrictLessThan, &span, &ctx.one())? {
        return Err(Error::Index(String::new()));
    }
    Ok([start, stop, step])
}

/// `MatrixSlice(parent, rowslice, colslice)`.
pub fn new(ctx: &Context, parent: &Expr, rows: &Index, cols: &Index) -> Result<Expr> {
    let (pr, pc) = shape(parent)?;
    let r = normalize(ctx, rows, &pr)?;
    let c = normalize(ctx, cols, &pc)?;
    let zero = ctx.zero();
    if is_true(ctx, Compound::StrictGreaterThan, &zero, &r[0])?
        || is_true(ctx, Compound::StrictLessThan, &pr, &r[1])?
        || is_true(ctx, Compound::StrictGreaterThan, &zero, &c[0])?
        || is_true(ctx, Compound::StrictLessThan, &pc, &c[1])?
    {
        return Err(Error::Index(String::new()));
    }
    if is(parent, MatClass::MatrixSlice) {
        let pa = parent.args();
        let row = slice_of_slice(ctx, pa[1].args(), &r)?;
        let col = slice_of_slice(ctx, pa[2].args(), &c)?;
        let tuple =
            |s: [Expr; 3]| Index::Slice(Some(s[0].clone()), Some(s[1].clone()), Some(s[2].clone()));
        return new(ctx, &pa[0], &tuple(row), &tuple(col));
    }
    Ok(raw(
        ctx,
        MatClass::MatrixSlice,
        vec![parent.clone(), ctx.tuple(&r)?, ctx.tuple(&c)?],
    ))
}

fn slice_of_slice(ctx: &Context, s: &[Expr], t: &[Expr; 3]) -> Result<[Expr; 3]> {
    let (start1, stop1, step1) = (&s[0], &s[1], &s[2]);
    let start = ctx.add_(vec![
        start1.clone(),
        ctx.mul_(vec![t[0].clone(), step1.clone()]),
    ]);
    let step = ctx.mul_(vec![step1.clone(), t[2].clone()]);
    let stop = ctx.add_(vec![
        start1.clone(),
        ctx.mul_(vec![step1.clone(), t[1].clone()]),
    ]);
    // `new` has compared `t` with the length of the inner slice. The end of
    // its last step can still lie beyond `stop1`.
    let zero = ctx.zero();
    let (up, down) = (Compound::StrictGreaterThan, Compound::StrictLessThan);
    let beyond = (is_true(ctx, up, step1, &zero)? && is_true(ctx, up, &stop, stop1)?)
        || (is_true(ctx, down, step1, &zero)? && is_true(ctx, down, &stop, stop1)?);
    Ok([start, if beyond { stop1.clone() } else { stop }, step])
}

/// `MatrixSlice.shape`.
pub fn shape_of(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    let dim = |s: &[Expr]| {
        let n = ctx.sub_(&s[1], &s[0]);
        if s[2].is_one() {
            Ok(n)
        } else {
            ctx.func(crate::Func::Ceiling, &[ctx.div_(&n, &s[2])])
        }
    };
    Ok((dim(e.args()[1].args())?, dim(e.args()[2].args())?))
}

/// `_entry(i, j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (r, c) = (e.args()[1].args(), e.args()[2].args());
    let ii = ctx.add_(vec![ctx.mul_(vec![i.clone(), r[2].clone()]), r[0].clone()]);
    let jj = ctx.add_(vec![ctx.mul_(vec![j.clone(), c[2].clone()]), c[0].clone()]);
    super::matexpr::entry(&e.args()[0], &ii, &jj)
}

/// `doit`: unchanged.
pub fn doit(e: &Expr) -> Result<Expr> {
    Ok(e.clone())
}
