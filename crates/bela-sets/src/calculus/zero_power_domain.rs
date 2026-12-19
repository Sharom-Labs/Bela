//! Exact real sign-cell analysis for zero/infinite-base scalar powers.
//!
//! Cells, values and substitutions are local immutable Expr identities. In
//! particular no temporary assumptions, Python evaluation or dummy symbols are
//! used. A recognized problem is either certified completely or unsupported.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::set_node::set_kind;
use crate::traverse::post_order;

fn unsupported() -> Error {
    Error::NotImplemented("Unable to certify the complete zero-power continuity domain.".into())
}

fn nonfinite(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::NaN | Special::ComplexInfinity | Special::Infinity | Special::NegativeInfinity
        )
    )
}

fn scalar_base(e: &Expr) -> bool {
    e.is_zero() || matches!(e.node(), Node::Special(Special::ComplexInfinity))
}

fn has(e: &Expr, x: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).contains(x)
}

enum Evaluation {
    /// A finite real continuous branch, or an exact nonfinite scalar.
    Value(Expr),
    /// An exact partition, not a sample-based guess at an atom's sign.
    Split(Vec<Expr>),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait CalculusZeroPowerDomainContextInternal {
    /// `None` only means this problem has no relevant scalar-power nodes.
    fn zero_power_continuous_domain(
        &self,
        f: &Expr,
        x: &Expr,
        domain: &Expr,
    ) -> Result<Option<Expr>>;
    /// Decompose into open intervals and exact included points. Closures are
    /// relative to the supplied finite domain, not a globally computed answer
    /// intersected with that domain afterwards.
    fn zero_power_cells(
        &self,
        set: &Expr,
        intervals: &mut Vec<Expr>,
        points: &mut Vec<Expr>,
    ) -> Result<()>;
    /// Local exact clipping avoids changing the public set canonicalization
    /// policy (which can leave even equal symbolic endpoints unevaluated).
    fn zero_power_clip(&self, set: &Expr, cell: &Expr) -> Result<Expr>;
    /// Remove only certified nonzero, constant signed factors from an ordering
    /// query. Generic polynomial solvers need not order symbolic coefficients.
    fn zero_power_order_operand(&self, e: &Expr, x: &Expr) -> Result<Expr>;
    fn zero_power_partition(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Vec<Expr>>;
}

impl CalculusZeroPowerDomainContextInternal for crate::Context {
    fn zero_power_continuous_domain(
        &self,
        f: &Expr,
        x: &Expr,
        domain: &Expr,
    ) -> Result<Option<Expr>> {
        if !post_order(std::slice::from_ref(f))
            .iter()
            .any(|e| matches!(e.node(), Node::Pow([b, _]) if scalar_base(b)))
        {
            return Ok(None);
        }
        self.check_all([f, x, domain])?;
        let mut pending = vec![];
        let mut points = vec![];
        self.zero_power_cells(domain, &mut pending, &mut points)?;
        let mut branches = vec![];
        while let Some(cell) = pending.pop() {
            match self.zero_power_branch(f, x, &cell)? {
                Evaluation::Value(value) => {
                    if !nonfinite(&value) {
                        branches.push((cell, value));
                    }
                }
                Evaluation::Split(parts) => {
                    // Every split must be genuine and completely representable.
                    // No arbitrary recursion/case budget may truncate a domain.
                    if parts.iter().any(|p| p == &cell) {
                        return Err(unsupported());
                    }
                    // Partitions come only from the trichotomy of a certified
                    // finite real expression. Their coverage is mathematical,
                    // not dependent on optional symbolic Union normalization.
                    for part in parts {
                        self.zero_power_cells(&part, &mut pending, &mut points)?;
                    }
                }
            }
        }
        let mut continuous_points = vec![];
        for point in points {
            // Evaluate the ORIGINAL expression: branch simplification must not
            // fill a denominator hole (e.g. 0**(x+1)/(x-2) at x=2).
            let value = self.subs(f, x, &point)?;
            if nonfinite(&value) {
                continue;
            }
            if facts(&value).real() != Some(true) || facts(&value).finite() != Some(true) {
                return Err(unsupported());
            }
            let mut continuous = true;
            for (cell, branch) in &branches {
                let iv = self.iv(cell).ok_or_else(unsupported)?;
                let direction = if iv.start == point {
                    "+"
                } else if iv.end == point {
                    "-"
                } else {
                    continue;
                };
                // Only resolved ordinary branches enter the limit engine.
                let limit = self.limit(branch, x, &point, direction)?;
                if has(&limit, x)
                    || (!nonfinite(&limit)
                        && (facts(&limit).real() != Some(true)
                            || facts(&limit).finite() != Some(true)))
                {
                    return Err(unsupported());
                }
                let delta = self.sub(&limit, &value)?;
                if delta.is_zero() {
                    continue;
                }
                if facts(&delta).zero() == Some(false) || nonfinite(&limit) {
                    continuous = false;
                    break;
                }
                return Err(unsupported());
            }
            if continuous {
                continuous_points.push(point);
            }
        }
        let mut result: Vec<_> = branches.into_iter().map(|(cell, _)| cell).collect();
        let mut isolated = vec![];
        for point in continuous_points {
            // Join only certified touching cells through an included continuous
            // point. Public symbolic Union simplification need not order every
            // parameter endpoint, and its old policy must remain unchanged.
            let left = result
                .iter()
                .position(|s| self.iv(s).is_some_and(|iv| iv.end == point));
            let right = result
                .iter()
                .position(|s| self.iv(s).is_some_and(|iv| iv.start == point));
            match (left, right) {
                (Some(l), Some(r)) => {
                    let a = self.iv(&result[l]).ok_or_else(unsupported)?;
                    let b = self.iv(&result[r]).ok_or_else(unsupported)?;
                    let merged = self.interval(&a.start, &b.end, a.lo, b.ro)?;
                    result.remove(l.max(r));
                    result.remove(l.min(r));
                    result.push(merged);
                }
                (Some(i), None) => {
                    let a = self.iv(&result[i]).ok_or_else(unsupported)?;
                    result[i] = self.interval(&a.start, &a.end, a.lo, false)?;
                }
                (None, Some(i)) => {
                    let a = self.iv(&result[i]).ok_or_else(unsupported)?;
                    result[i] = self.interval(&a.start, &a.end, false, a.ro)?;
                }
                (None, None) => isolated.push(point),
            }
        }
        result.push(self.finite_set(isolated, true)?);
        Ok(Some(self.set_union(result, true)?))
    }
    fn zero_power_cells(
        &self,
        set: &Expr,
        intervals: &mut Vec<Expr>,
        points: &mut Vec<Expr>,
    ) -> Result<()> {
        match set_kind(set) {
            Some(Compound::EmptySet) => {}
            Some(Compound::FiniteSet) => {
                for p in set.args() {
                    if !points.contains(p) {
                        points.push(p.clone());
                    }
                }
            }
            Some(Compound::Union) => {
                for part in set.args() {
                    self.zero_power_cells(part, intervals, points)?;
                }
            }
            Some(Compound::Interval | Compound::Reals) => {
                let iv = self.iv(set).ok_or_else(unsupported)?;
                let open = self.interval(&iv.start, &iv.end, true, true)?;
                if set_kind(&open) != Some(Compound::EmptySet) {
                    intervals.push(open);
                }
                for (p, included) in [(iv.start, !iv.lo), (iv.end, !iv.ro)] {
                    if included && !points.contains(&p) {
                        points.push(p);
                    }
                }
            }
            _ => return Err(unsupported()),
        }
        Ok(())
    }
    fn zero_power_clip(&self, set: &Expr, cell: &Expr) -> Result<Expr> {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let cmp = |a: &Expr, b: &Expr| -> Result<std::cmp::Ordering> {
            if a == b {
                return Ok(Equal);
            }
            for (a, b, order) in [(a, b, Less), (b, a, Greater)] {
                let lt = self.relational(Compound::StrictLessThan, a, b)?;
                if matches!(lt.node(), Node::Special(Special::True)) {
                    return Ok(order);
                }
            }
            Err(unsupported())
        };
        let c = self.iv(cell).ok_or_else(unsupported)?;
        match set_kind(set) {
            Some(Compound::EmptySet) => Ok(self.empty_set()),
            Some(Compound::Union) => {
                let parts = set
                    .args()
                    .iter()
                    .map(|s| self.zero_power_clip(s, cell))
                    .collect::<Result<Vec<_>>>()?;
                self.set_union(parts, true)
            }
            Some(Compound::FiniteSet) => {
                let mut points = vec![];
                for p in set.args() {
                    if cmp(&c.start, p)? == Less && cmp(p, &c.end)? == Less {
                        points.push(p.clone());
                    }
                }
                self.finite_set(points, true)
            }
            Some(Compound::Interval | Compound::Reals) => {
                let s = self.iv(set).ok_or_else(unsupported)?;
                let (start, lo) = match cmp(&s.start, &c.start)? {
                    Less | Equal => (c.start, true),
                    Greater => (s.start, s.lo),
                };
                let (end, ro) = match cmp(&s.end, &c.end)? {
                    Greater | Equal => (c.end, true),
                    Less => (s.end, s.ro),
                };
                if cmp(&start, &end)? == Greater {
                    return Ok(self.empty_set());
                }
                self.interval(&start, &end, lo, ro)
            }
            _ => Err(unsupported()),
        }
    }
    fn zero_power_order_operand(&self, e: &Expr, x: &Expr) -> Result<Expr> {
        let Node::Mul(factors) = e.node() else {
            return Ok(e.clone());
        };
        let mut sign = 1;
        let mut keep = vec![];
        for factor in factors {
            if !has(factor, x) && facts(factor).positive() == Some(true) {
                continue;
            }
            if !has(factor, x) && facts(factor).negative() == Some(true) {
                sign = -sign;
                continue;
            }
            keep.push(factor.clone());
        }
        keep.push(self.int(sign));
        self.mul(keep)
    }
    fn zero_power_partition(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Vec<Expr>> {
        let e = self.zero_power_order_operand(e, x)?;
        let mut sets = vec![];
        for op in [Compound::StrictGreaterThan, Compound::StrictLessThan] {
            let relation = self.relational(op, &e, &self.zero())?;
            let solved = crate::ext::solve::solveset(self, &relation, x, &self.reals())?;
            sets.push(self.zero_power_clip(&solved, cell)?);
        }
        let solved = crate::ext::solve::solveset(self, &e, x, &self.reals())?;
        sets.push(self.zero_power_clip(&solved, cell)?);
        Ok(sets)
    }
}

/// Helpers whose argument or result types are internal to this implementation.
trait CalculusZeroPowerDomainLocalContextInternal {
    /// Resolve sign/zero tests only when they hold throughout this exact cell.
    fn zero_power_sign(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Evaluation>;
    fn zero_power_nonzero(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Evaluation>;
    fn zero_power_branch(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Evaluation>;
}

impl CalculusZeroPowerDomainLocalContextInternal for crate::Context {
    fn zero_power_sign(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Evaluation> {
        let sets = self.zero_power_partition(e, x, cell)?;
        for (set, sign) in sets.iter().zip([1, -1, 0]) {
            if set == cell {
                return Ok(Evaluation::Value(self.int(sign)));
            }
        }
        Ok(Evaluation::Split(sets))
    }

    fn zero_power_nonzero(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Evaluation> {
        if e.is_zero() {
            return Ok(Evaluation::Value(self.zero()));
        }
        let operand = self.zero_power_order_operand(e, x)?;
        let solved = crate::ext::solve::solveset(self, &operand, x, &self.reals())?;
        let zeros = self.zero_power_clip(&solved, cell)?;
        if self.set_is_empty(&zeros)? == Some(true) {
            return Ok(Evaluation::Value(self.one()));
        }
        if &zeros == cell {
            return Ok(Evaluation::Value(self.zero()));
        }
        Ok(Evaluation::Split(self.zero_power_partition(e, x, cell)?))
    }

    fn zero_power_branch(&self, e: &Expr, x: &Expr, cell: &Expr) -> Result<Evaluation> {
        use Evaluation::{Split, Value};
        if e == x
            || (facts(e).real() == Some(true) && facts(e).finite() == Some(true) && !has(e, x))
            || nonfinite(e)
        {
            return Ok(Value(e.clone()));
        }
        let mut args = vec![];
        for arg in e.args() {
            match self.zero_power_branch(arg, x, cell)? {
                Value(v) => args.push(v),
                Split(parts) => return Ok(Split(parts)),
            }
        }
        let result = match e.node() {
            Node::Add(_) => {
                if args.iter().any(nonfinite) {
                    for a in &mut args {
                        if !nonfinite(a) {
                            *a = self.zero();
                        }
                    }
                }
                self.add(args)?
            }
            Node::Mul(_) => {
                if args
                    .iter()
                    .any(|a| matches!(a.node(), Node::Special(Special::NaN)))
                {
                    return Ok(Value(self.nan()));
                }
                if args.iter().any(nonfinite) {
                    // zoo * a nonzero finite real is zoo, but zoo * 0 is nan.
                    // Split at all zeros before allowing parent cancellation.
                    for a in &mut args {
                        if !nonfinite(a) {
                            match self.zero_power_sign(a, x, cell)? {
                                Value(v) => *a = v,
                                Split(parts) => return Ok(Split(parts)),
                            }
                        }
                    }
                }
                self.mul(args)?
            }
            Node::Pow(_) => {
                let (base, exponent) = (&args[0], &args[1]);
                if scalar_base(base) && !nonfinite(exponent) {
                    let sign = match self.zero_power_sign(exponent, x, cell)? {
                        Value(v) => v,
                        Split(parts) => return Ok(Split(parts)),
                    };
                    self.pow(base, &sign)?
                } else if nonfinite(base) || nonfinite(exponent) {
                    let value = self.pow(base, exponent)?;
                    if !nonfinite(&value)
                        && (facts(&value).real() != Some(true)
                            || facts(&value).finite() != Some(true))
                    {
                        return Err(unsupported());
                    }
                    value
                } else if facts(exponent).integer() == Some(true) && !has(exponent, x) {
                    if facts(exponent).negative() != Some(false) {
                        match self.zero_power_nonzero(base, x, cell)? {
                            Value(v) if v.is_zero() => {
                                return self.zero_power_branch(&self.pow(&v, exponent)?, x, cell);
                            }
                            Value(_) => {}
                            Split(parts) => return Ok(Split(parts)),
                        }
                    }
                    self.pow(base, exponent)?
                } else {
                    // Noninteger/variable powers require a positive base on
                    // the entire cell. Negative-base complex conventions are
                    // deliberately not inferred from a real parameter domain.
                    let sign = match self.zero_power_sign(base, x, cell)? {
                        Value(v) => v,
                        Split(parts) => return Ok(Split(parts)),
                    };
                    if sign != self.one() {
                        return Err(unsupported());
                    }
                    self.pow(base, exponent)?
                }
            }
            Node::Func(func, _) => {
                if !matches!(
                    func,
                    Func::Sin
                        | Func::Cos
                        | Func::Exp
                        | Func::Sinh
                        | Func::Cosh
                        | Func::Tanh
                        | Func::Sech
                        | Func::Atan
                        | Func::Asinh
                        | Func::Abs
                ) {
                    return Err(unsupported());
                }
                let value = self.func(*func, &args)?;
                if args.iter().any(nonfinite)
                    && !nonfinite(&value)
                    && (facts(&value).real() != Some(true) || facts(&value).finite() != Some(true))
                {
                    return Err(unsupported());
                }
                value
            }
            _ => return Err(unsupported()),
        };
        Ok(Value(result))
    }
}
