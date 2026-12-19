//! Operations on sequences: `coeff_mul`, the termwise `_add` and `_mul`
//! of two sequences, and `SeqAdd` and `SeqMul` with their reduction.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{SeriesClass, seq_class};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};

/// `SeqAdd` or `SeqMul`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Add,
    Mul,
}

impl Op {
    fn class(self) -> SeriesClass {
        match self {
            Op::Add => SeriesClass::SeqAdd,
            Op::Mul => SeriesClass::SeqMul,
        }
    }
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
#[path = "ops/periodic_alignment_tests.rs"]
mod periodic_alignment_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SequencesOpsContext {
    /// `seq.coeff_mul(coeff)`: the sequence with every term multiplied by
    /// `coeff` (SymPy's `Mul(seq, coeff)` for the classes without one).
    fn seq_coeff_mul(&self, e: &Expr, coeff: &Expr) -> Result<Expr>;
    /// `SeqAdd(*args, evaluate=evaluate)`; the arguments are sequences.
    fn seq_add_new(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr>;
    /// `SeqMul(*args, evaluate=evaluate)`.
    fn seq_mul_new(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr>;
}

impl SequencesOpsContext for crate::Context {
    fn seq_coeff_mul(&self, e: &Expr, coeff: &Expr) -> Result<Expr> {
        let a = e.args();
        match seq_class(e) {
            Some(SeriesClass::EmptySequence) => Ok(e.clone()),
            Some(SeriesClass::SeqPer) => {
                let per: Vec<Expr> = a[0]
                    .args()
                    .iter()
                    .map(|x| self.mul_(vec![x.clone(), coeff.clone()]))
                    .collect();
                let limits = super::LimitsArg::Seq(a[1].args().to_vec());
                self.seq_per_new(&self.tuple_(per), Some(&limits))
            }
            Some(SeriesClass::SeqFormula) => {
                let f = self.mul_(vec![a[0].clone(), coeff.clone()]);
                let limits = super::LimitsArg::Seq(a[1].args().to_vec());
                self.seq_formula_new(&f, Some(&limits))
            }
            // `Mul(self, other)` fails on a sequence, which is no `Expr`.
            _ => {
                let rational = matches!(
                    coeff.as_number(),
                    Some(crate::number::Number::Integer(_) | crate::number::Number::Rational(_))
                );
                let method = if rational {
                    "as_coeff_Mul"
                } else {
                    "as_base_exp"
                };
                Err(Error::Attribute(format!(
                    "'{}' object has no attribute '{method}'",
                    crate::order::class_name(e)
                )))
            }
        }
    }
    fn seq_add_new(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        self.seq_op_new(Op::Add, args, evaluate)
    }
    fn seq_mul_new(&self, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        self.seq_op_new(Op::Mul, args, evaluate)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SequencesOpsContextInternal {
    /// `s._add(t)` (`op` Add) or `s._mul(t)`: the termwise sum or product
    /// of two sequences of the same class, or `None`.
    fn seq_binop(&self, op: Op, s: &Expr, t: &Expr) -> Result<Option<Expr>>;
    /// `s._intersect_interval(t)`: the `(inf, sup)` of the intersection of
    /// their intervals.
    fn intersect_interval(&self, s: &Expr, t: &Expr) -> Result<(Expr, Expr)>;
    fn seq_op_new(&self, op: Op, args: Vec<Expr>, evaluate: bool) -> Result<Expr>;
    /// `SeqAdd.reduce(args)` or `SeqMul.reduce(args)`: combine pairs of
    /// sequences that know how to, until none do.
    fn seq_reduce(&self, op: Op, args: Vec<Expr>) -> Result<Expr>;
    /// `ordered(args, SeqBase._start_key)`: by start (`oo` for a sequence
    /// without one), ties by node count and then `default_sort_key`.
    fn ordered_by_start(&self, args: Vec<Expr>) -> Result<Vec<Expr>>;
}

impl SequencesOpsContextInternal for crate::Context {
    fn seq_binop(&self, op: Op, s: &Expr, t: &Expr) -> Result<Option<Expr>> {
        let (cs, ct) = (seq_class(s), seq_class(t));
        if cs != ct {
            return Ok(None);
        }
        let combine = |a: &Expr, b: &Expr| match op {
            Op::Add => self.add_(vec![a.clone(), b.clone()]),
            Op::Mul => self.mul_(vec![a.clone(), b.clone()]),
        };
        let (sa, ta) = (s.args(), t.args());
        match cs {
            Some(SeriesClass::SeqPer) => {
                let (per1, per2) = (sa[0].args(), ta[0].args());
                let (l1, l2) = (per1.len(), per2.len());
                let per_length = l1 / gcd(l1, l2) * l2;
                let (start, stop) = self.intersect_interval(s, t)?;
                // #29030: each period is anchored at its own start (or
                // stop when unbounded below), not at the new interval.
                let negative_infinity = |e: &Expr| {
                    matches!(
                        e.node(),
                        crate::Node::Special(crate::Special::NegativeInfinity)
                    )
                };
                let backward = negative_infinity(&start);
                let anchor = if backward { &stop } else { &start };
                let shift = |seq: &Expr, length: usize| -> Option<(usize, bool)> {
                    let bounds = seq.args()[1].args();
                    let seq_backward = negative_infinity(&bounds[1]);
                    let displacement = if seq_backward {
                        self.sub_(&bounds[2], anchor)
                    } else {
                        self.sub_(anchor, &bounds[1])
                    };
                    // A symbolic or fractional displacement cannot be
                    // aligned safely. Keep the unevaluated sequence op.
                    displacement.as_number()?.as_integer()?;
                    // Reduce BEFORE narrowing: sequence bounds may be
                    // arbitrary-size integers, even for tiny periods.
                    let reduced = self.func_(
                        crate::expr::Func::Mod,
                        vec![displacement, self.int(length as i64)],
                    );
                    let offset = reduced.as_number()?.as_integer()?.to_i64()? as usize;
                    Some((offset, backward == seq_backward))
                };
                let (Some(shift1), Some(shift2)) = (shift(s, l1), shift(t, l2)) else {
                    return Ok(None);
                };
                let index = |(offset, forward): (usize, bool), length: usize, i: usize| {
                    let phase = i % length;
                    if forward {
                        (offset + phase) % length
                    } else {
                        (offset + length - phase) % length
                    }
                };
                let x = sa[1].args()[0].clone();
                let other_x = &ta[1].args()[0];
                let per2 = if &x == other_x {
                    per2.to_vec()
                } else {
                    per2.iter()
                        .map(|p| self.subs(p, other_x, &x))
                        .collect::<Result<Vec<_>>>()?
                };
                let new_per: Vec<Expr> = (0..per_length)
                    .map(|i| combine(&per1[index(shift1, l1, i)], &per2[index(shift2, l2, i)]))
                    .collect();
                let limits = super::LimitsArg::Seq(vec![x, start, stop]);
                self.seq_per_new(&self.tuple_(new_per), Some(&limits))
                    .map(Some)
            }
            Some(SeriesClass::SeqFormula) => {
                let (v1, v2) = (&sa[1].args()[0], &ta[1].args()[0]);
                let formula = combine(&sa[0], &self.subs(&ta[0], v2, v1)?);
                let (start, stop) = self.intersect_interval(s, t)?;
                let limits = super::LimitsArg::Seq(vec![v1.clone(), start, stop]);
                self.seq_formula_new(&formula, Some(&limits)).map(Some)
            }
            _ => Ok(None),
        }
    }
    fn intersect_interval(&self, s: &Expr, t: &Expr) -> Result<(Expr, Expr)> {
        let i = self.set_intersection(
            vec![self.seq_interval_set(s)?, self.seq_interval_set(t)?],
            true,
        )?;
        Ok((self.set_inf(&i)?, self.set_sup(&i)?))
    }
    fn seq_op_new(&self, op: Op, args: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        let mut flat = vec![];
        for a in args {
            if seq_class(&a).is_none() {
                return Err(Error::Type(
                    "Input must be Sequences or  iterables of Sequences".into(),
                ));
            }
            if seq_class(&a) == Some(op.class()) {
                flat.extend(a.args().iter().cloned());
            } else {
                flat.push(a);
            }
        }
        if op == Op::Add {
            flat.retain(|a| seq_class(a) != Some(SeriesClass::EmptySequence));
        }
        if flat.is_empty() {
            return Ok(self.empty_sequence());
        }
        let sets = flat
            .iter()
            .map(|a| self.seq_interval_set(a))
            .collect::<Result<Vec<_>>>()?;
        let both = self.set_intersection(sets, true)?;
        if matches!(both.node(), crate::Node::Compound(Compound::EmptySet, _)) {
            return Ok(self.empty_sequence());
        }
        if evaluate {
            return self.seq_reduce(op, flat);
        }
        let flat = self.ordered_by_start(flat)?;
        Ok(self.seq_raw(op.class(), flat))
    }
    fn seq_reduce(&self, op: Op, mut args: Vec<Expr>) -> Result<Expr> {
        loop {
            let mut new_args = None;
            'outer: for (id1, s) in args.iter().enumerate() {
                for (id2, t) in args.iter().enumerate() {
                    if id1 == id2 {
                        continue;
                    }
                    if let Some(new_seq) = self.seq_binop(op, s, t)? {
                        let mut v: Vec<Expr> = args
                            .iter()
                            .filter(|a| *a != s && *a != t)
                            .cloned()
                            .collect();
                        v.push(new_seq);
                        new_args = Some(v);
                        break 'outer;
                    }
                }
            }
            match new_args {
                Some(v) => args = v,
                None => break,
            }
        }
        if args.len() == 1 {
            return Ok(args.pop().expect("one sequence"));
        }
        self.seq_op_new(op, args, false)
    }
    fn ordered_by_start(&self, args: Vec<Expr>) -> Result<Vec<Expr>> {
        let mut groups: Vec<(Expr, Vec<Expr>)> = vec![];
        for a in args {
            let start = match self.seq_start(&a) {
                Ok(s) => s,
                Err(Error::NotImplemented(_)) => self.oo(),
                Err(e) => return Err(e),
            };
            match groups.iter_mut().find(|(k, _)| *k == start) {
                Some((_, v)) => v.push(a),
                None => groups.push((start, vec![a])),
            }
        }
        // `sorted(d.keys())`: an insertion sort by `<`, which must decide.
        let mut sorted: Vec<(Expr, Vec<Expr>)> = vec![];
        for g in groups {
            let mut pos = sorted.len();
            for (i, (k, _)) in sorted.iter().enumerate() {
                if self.rel_truth(&self.relational(Compound::StrictLessThan, &g.0, k)?)? {
                    pos = i;
                    break;
                }
            }
            sorted.insert(pos, g);
        }
        let mut out = vec![];
        for (_, mut v) in sorted {
            crate::order::ordered(&mut v);
            out.extend(v);
        }
        Ok(out)
    }
}
