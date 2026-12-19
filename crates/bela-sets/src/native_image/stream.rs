//! Fair lazy enumeration of countable image bases, with engine-value deduplication.
use crate::prelude::*;
use bela_core::hash::ExprSet;
use bela_core::set_node::set_kind;
use bela_core::{Compound, Context, Error, Expr, Integer, Result};

struct Source {
    set: Expr,
    finite: Option<Vec<Expr>>,
    size: Option<usize>,
}

impl Source {
    fn new(c: &Context, set: &Expr) -> Result<Self> {
        let (finite, size) = match set_kind(set) {
            Some(Compound::Naturals | Compound::Naturals0 | Compound::Integers) => (None, None),
            Some(Compound::Range) => {
                let n = c.range_size(set)?;
                let len = n
                    .as_number()
                    .and_then(|v| v.as_integer())
                    .and_then(Integer::to_i64)
                    .and_then(|n| usize::try_from(n).ok());
                (None, len)
            }
            _ => {
                let elements = c.set_elements(set)?;
                let len = elements.len();
                (Some(elements), Some(len))
            }
        };
        Ok(Self {
            set: set.clone(),
            finite,
            size,
        })
    }

    fn at(&self, c: &Context, index: usize) -> Result<Option<Expr>> {
        if let Some(elems) = &self.finite {
            return Ok(elems.get(index).cloned());
        }
        let value = match set_kind(&self.set) {
            Some(Compound::Naturals0) => c.integer(Integer::from_big(index.into())),
            Some(Compound::Naturals) => {
                c.add([c.one(), c.integer(Integer::from_big(index.into()))])?
            }
            Some(Compound::Integers) => {
                let magnitude = index.div_ceil(2);
                let e = c.integer(Integer::from_big(magnitude.into()));
                if index % 2 == 0 {
                    c.neg_(&e)
                } else {
                    e
                }
            }
            _ => return c.range_iter_item(&self.set, index),
        };
        Ok(Some(value))
    }
}

struct ImageIter {
    c: Context,
    lambda: Expr,
    bases: Vec<Source>,
    indices: Vec<usize>,
    diagonal: usize,
    last_diagonal: Option<usize>,
    finished: bool,
    seen: ExprSet,
}

impl ImageIter {
    // Progress through the weak compositions of each sum, rightmost
    // coordinate first. Every finite index tuple is reached even when
    // two or more factors are infinite.
    fn advance(&mut self) -> Result<()> {
        let last = self.indices.len() - 1;
        let mut suffix = self.indices[last];
        for i in (0..last).rev() {
            if suffix != 0 {
                self.indices[i] += 1;
                self.indices[i + 1..].fill(0);
                self.indices[last] = suffix - 1;
                return Ok(());
            }
            suffix += self.indices[i];
        }
        if self.last_diagonal == Some(self.diagonal) {
            self.finished = true;
            return Ok(());
        }
        self.diagonal = self.diagonal.checked_add(1).ok_or(Error::Memory)?;
        self.indices.fill(0);
        self.indices[last] = self.diagonal;
        Ok(())
    }

    fn next_unique(&mut self) -> Result<Option<Expr>> {
        // The image of an arbitrary expression can be finite without a
        // computable bound. Refuse a stalled next() instead of hanging.
        for _ in 0..65_536 {
            if self.finished {
                return Ok(None);
            }
            let mut point = Vec::with_capacity(self.indices.len());
            for (base, &index) in self.bases.iter().zip(&self.indices) {
                let Some(v) = base.at(&self.c, index)? else {
                    break;
                };
                point.push(v);
            }
            self.advance()?;
            if point.len() == self.bases.len() {
                let value = self.c.lambda_call(&self.lambda, &point)?;
                if self.seen.insert(value.clone()) {
                    return Ok(Some(value));
                }
            }
        }
        Err(Error::Unsupported(
            "image iteration could not find another distinct point within its work limit".into(),
        ))
    }
}

/// A finite or lazy iterator over the distinct values of an ImageSet.
pub fn image_iter(
    set: &Expr,
) -> Result<Option<impl Iterator<Item = Result<Expr>> + Send + 'static>> {
    let Some((lambda, factors)) = set
        .args()
        .split_first()
        .filter(|_| set_kind(set) == Some(Compound::ImageSet))
    else {
        return Ok(None);
    };
    if factors.is_empty() {
        return Err(Error::Type("an image needs a base set".into()));
    }
    let c = set.context();
    let bases = factors
        .iter()
        .map(|b| Source::new(&c, b))
        .collect::<Result<Vec<_>>>()?;
    let finished = bases.iter().any(|b| b.size == Some(0));
    let last_diagonal = bases
        .iter()
        .try_fold(0usize, |acc, b| acc.checked_add(b.size?.saturating_sub(1)));
    let indices = vec![0; bases.len()];
    let mut iter = ImageIter {
        c,
        lambda: lambda.clone(),
        bases,
        indices,
        diagonal: 0,
        last_diagonal,
        finished,
        seen: ExprSet::default(),
    };
    Ok(Some(std::iter::from_fn(move || match iter.next_unique() {
        Ok(None) => None,
        Ok(Some(e)) => Some(Ok(e)),
        Err(e) => {
            iter.finished = true;
            Some(Err(e))
        }
    })))
}
