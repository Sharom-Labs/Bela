//! The terms of a sequence: `coeff`, `_ith_point`, indexing and
//! iteration.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{SeriesClass, seq_class};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::hash::ExprMap;

/// The terms of `iter(seq)`: `seq.length` of them, or, for a
/// `RecursiveSeq`, without end.
pub struct SeqTerms {
    ctx: Context,
    seq: Expr,
    i: i64,
    len: Option<i64>,
}

/// `RecursiveSeq.cache`: `y(start + k)` to its term, and the number of
/// terms.
type Cache = (ExprMap<Expr>, i64);

impl SeqTerms {
    /// `iter(seq)`.
    pub fn iter(ctx: &Context, seq: &Expr) -> Result<SeqTerms> {
        let len = match seq_class(seq) {
            Some(SeriesClass::RecursiveSeq) => None,
            Some(SeriesClass::EmptySequence) => Some(0),
            // `SeriesBase.__iter__`: while `i < self.length`.
            None if crate::fourier::fourier_class(seq).is_some() => ctx
                .fourier_length(seq)?
                .as_number()
                .and_then(|n| n.as_integer())
                .and_then(|i| i.to_i64()),
            None if crate::formal::fps_class(seq).is_some() => None,
            _ => Some(ctx.seq_int_length(seq)?),
        };
        Ok(SeqTerms {
            ctx: ctx.clone(),
            seq: seq.clone(),
            i: 0,
            len,
        })
    }

    /// The next term, or `None` at the end.
    pub fn next_term(&mut self) -> Result<Option<Expr>> {
        let c = self.ctx.clone();
        if seq_class(&self.seq) == Some(SeriesClass::RecursiveSeq) {
            let index = c.add_(vec![self.seq.args()[4].clone(), c.int(self.i)]);
            self.i += 1;
            return c.recursive_coeff(&self.seq, &index).map(Some);
        }
        if self.len.is_some_and(|l| self.i >= l) {
            return Ok(None);
        }
        if crate::fourier::fourier_class(&self.seq).is_some() {
            let pt = c.int(self.i);
            self.i += 1;
            return c.fourier_term_at(&self.seq, &pt).map(Some);
        }
        if crate::formal::fps_class(&self.seq).is_some() {
            let pt = c.int(self.i);
            self.i += 1;
            return c.fps_term(&self.seq, &pt).map(Some);
        }
        let pt = c.seq_ith_point(&self.seq, self.i)?;
        self.i += 1;
        c.seq_coeff(&self.seq, &pt).map(Some)
    }
}

/// The number of `RecursiveSeq` caches kept.
const CACHES: usize = 32;

thread_local! {
    /// The caches of the `RecursiveSeq`s used last, most recent last.
    static RECURSIVE_CACHES: std::cell::RefCell<Vec<(Expr, Cache)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn take_cache(seq: &Expr) -> Option<Cache> {
    RECURSIVE_CACHES.with(|c| {
        let mut c = c.borrow_mut();
        let i = c.iter().position(|(s, _)| s == seq)?;
        Some(c.remove(i).1)
    })
}

fn store_cache(seq: &Expr, cache: Cache) {
    RECURSIVE_CACHES.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() == CACHES {
            c.remove(0);
        }
        c.push((seq.clone(), cache));
    });
}

/// Forget the `RecursiveSeq` caches (they keep their nodes alive).
pub fn clear_caches() {
    RECURSIVE_CACHES.with(|c| c.borrow_mut().clear());
}

fn is_neg_inf(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NegativeInfinity))
}

/// `str(seq.interval)`: a set, or `RecursiveSeq`'s pair as a Python
/// tuple.
fn interval_str(e: &Expr) -> String {
    if matches!(e.node(), Node::Compound(Compound::Tuple, _)) {
        let items: Vec<String> = e.args().iter().map(bela_core::display::to_str).collect();
        return format!("({})", items.join(", "));
    }
    bela_core::display::to_str(e)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SequencesCoeffContext {
    /// `seq.coeff(pt)`: the term at index `pt`, an `IndexError` outside the
    /// interval.
    fn seq_coeff(&self, e: &Expr, pt: &Expr) -> Result<Expr>;
    /// `seq._ith_point(i)`: the index of the `i`-th term, counted from the
    /// start (from the stop for a sequence unbounded below).
    fn seq_ith_point(&self, e: &Expr, i: i64) -> Result<Expr>;
    /// `seq.length` as a Python `int` (for `range(seq.length)`).
    fn seq_int_length(&self, e: &Expr) -> Result<i64>;
    /// `seq[start:stop:step]` (`range` semantics, `stop` defaulting to
    /// the length).
    fn seq_slice(
        &self,
        e: &Expr,
        start: Option<i64>,
        stop: Option<i64>,
        step: Option<i64>,
    ) -> Result<Vec<Expr>>;
}

impl SequencesCoeffContext for crate::Context {
    fn seq_coeff(&self, e: &Expr, pt: &Expr) -> Result<Expr> {
        let (start, stop) = (self.seq_start(e)?, self.seq_stop(e)?);
        let below = self.rel_truth(&self.relational(Compound::StrictLessThan, pt, &start)?)?;
        if below || self.rel_truth(&self.relational(Compound::StrictGreaterThan, pt, &stop)?)? {
            let interval = self.seq_interval(e)?;
            return Err(Error::Index(format!(
                "Index {} out of bounds {}",
                bela_core::display::to_str(pt),
                interval_str(&interval)
            )));
        }
        self.seq_eval_coeff(e, pt)
    }
    fn seq_ith_point(&self, e: &Expr, i: i64) -> Result<Expr> {
        let start = self.seq_start(e)?;
        if is_neg_inf(&start) {
            Ok(self.sub_(&self.seq_stop(e)?, &self.int(i)))
        } else {
            Ok(self.add_(vec![start, self.int(i)]))
        }
    }
    fn seq_int_length(&self, e: &Expr) -> Result<i64> {
        let l = self.seq_length(e)?;
        l.as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
            .ok_or_else(|| {
                Error::Type(format!(
                    "'{}' object cannot be interpreted as an integer",
                    crate::order::class_name(&l)
                ))
            })
    }
    fn seq_slice(
        &self,
        e: &Expr,
        start: Option<i64>,
        stop: Option<i64>,
        step: Option<i64>,
    ) -> Result<Vec<Expr>> {
        let start = start.unwrap_or(0);
        let stop = match stop {
            Some(s) => s,
            None => self.seq_int_length(e)?,
        };
        let step = step.filter(|s| *s != 0).unwrap_or(1);
        let mut out = vec![];
        let mut i = start;
        while (step > 0 && i < stop) || (step < 0 && i > stop) {
            out.push(self.seq_coeff(e, &self.seq_ith_point(e, i)?)?);
            i += step;
        }
        Ok(out)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SequencesCoeffContextInternal {
    /// `seq._eval_coeff(pt)`.
    fn seq_eval_coeff(&self, e: &Expr, pt: &Expr) -> Result<Expr>;
    /// `RecursiveSeq._eval_coeff(index)`, extending the sequence's cache.
    fn recursive_coeff(&self, seq: &Expr, index: &Expr) -> Result<Expr>;
    fn initial_cache(&self, seq: &Expr) -> Result<Cache>;
    fn recursive_coeff_with(&self, seq: &Expr, index: &Expr, cache: &mut Cache) -> Result<Expr>;
}

impl SequencesCoeffContextInternal for crate::Context {
    fn seq_eval_coeff(&self, e: &Expr, pt: &Expr) -> Result<Expr> {
        let a = e.args();
        match seq_class(e) {
            Some(SeriesClass::SeqPer) => {
                let period = self.int(a[0].args().len() as i64);
                let (start, stop) = (self.seq_start(e)?, self.seq_stop(e)?);
                let offset = if is_neg_inf(&start) {
                    self.sub_(&stop, pt)
                } else {
                    self.sub_(pt, &start)
                };
                let idx = self.func_(crate::expr::Func::Mod, vec![offset, period]);
                let i = idx
                    .as_number()
                    .and_then(|n| n.as_integer())
                    .and_then(|i| i.to_i64())
                    .ok_or_else(|| {
                        Error::Type("tuple indices must be integers or slices, not Mod".into())
                    })?;
                let x = &a[1].args()[0];
                self.subs(&a[0].args()[i as usize], x, pt)
            }
            Some(SeriesClass::SeqFormula) => self.subs(&a[0], &a[1].args()[0], pt),
            Some(SeriesClass::SeqAdd) => {
                let mut s = self.zero();
                for q in a {
                    s = self.add_(vec![s, self.seq_coeff(q, pt)?]);
                }
                Ok(s)
            }
            Some(SeriesClass::SeqMul) => {
                let mut p = self.one();
                for q in a {
                    p = self.mul_(vec![p, self.seq_coeff(q, pt)?]);
                }
                Ok(p)
            }
            Some(SeriesClass::RecursiveSeq) => self.recursive_coeff(e, pt),
            _ => Err(Error::NotImplemented(format!(
                "The _eval_coeff method should be added to{} to return coefficient so it is \
                 availablewhen coeff calls it.",
                crate::order::class_name(e)
            ))),
        }
    }
    fn recursive_coeff(&self, seq: &Expr, index: &Expr) -> Result<Expr> {
        let mut cache = match take_cache(seq) {
            Some(c) => c,
            None => self.initial_cache(seq)?,
        };
        let r = self.recursive_coeff_with(seq, index, &mut cache);
        store_cache(seq, cache);
        r
    }
    fn initial_cache(&self, seq: &Expr) -> Result<Cache> {
        let a = seq.args();
        let mut cache = ExprMap::default();
        for (k, init) in a[3].args().iter().enumerate() {
            let at = self.add_(vec![a[4].clone(), self.int(k as i64)]);
            cache.insert(self.rebuild(a[1].node(), vec![at])?, init.clone());
        }
        Ok((cache, a[3].args().len() as i64))
    }
    fn recursive_coeff_with(&self, seq: &Expr, index: &Expr, cache: &mut Cache) -> Result<Expr> {
        let a = seq.args();
        let (recurrence, yn, n, start) = (&a[0], &a[1], &a[2], &a[4]);
        let y_at = |i: &Expr| self.rebuild(yn.node(), vec![i.clone()]);
        let get = |cache: &Cache, key: &Expr| {
            cache
                .0
                .get(key)
                .cloned()
                .ok_or_else(|| Error::Key(bela_core::display::to_str(key)))
        };
        let rel = self.sub_(index, start);
        let lt = self.relational(Compound::StrictLessThan, &rel, &self.int(cache.1))?;
        if self.rel_truth(&lt)? {
            return get(cache, &y_at(index)?);
        }
        // The cache length counts offsets from `start`, not absolute
        // indices. Extend it through the offset of the requested term.
        let offset = rel
            .as_number()
            .and_then(|n| n.as_integer())
            .and_then(|i| i.to_i64())
            .ok_or_else(|| Error::Type("object cannot be interpreted as an integer".into()))?;
        for cur in cache.1..=offset {
            let seq_index = self.add_(vec![start.clone(), self.int(cur)]);
            let mut m = ExprMap::default();
            m.insert(n.clone(), seq_index.clone());
            let r = crate::subs::xreplace(std::slice::from_ref(recurrence), &m)?;
            let new_term = crate::subs::xreplace(&r, &cache.0)?.remove(0);
            cache.0.insert(y_at(&seq_index)?, new_term);
            cache.1 += 1;
        }
        get(cache, &y_at(index)?)
    }
}
