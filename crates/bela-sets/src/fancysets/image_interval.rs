//! The part of an image `{f(n) : n in base}` that lies in an interval.
//!
//! The interval is pulled back to the parameter: `f(n)` lies in it for the
//! `n` of a union of intervals, and the image of the base set intersected
//! with that union is the answer. SymPy inverts `f` at both ends and uses the
//! interval between the results, which is right only for a continuous,
//! monotonic `f` with two finite ends.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::number::Number;
use crate::set_node::{is_finiteset, set_kind};
use crate::{Iv, fuzzy_bool};

/// A finite part with more elements than this stays an image of a `Range`.
const MOST_LISTED: i64 = 10_000;

fn is_kind(s: &Expr, k: Compound) -> bool {
    set_kind(s) == Some(k)
}

/// An undecided comparison is no error here: the rule does not apply.
fn undecided<T>(r: Result<Option<T>>) -> Result<Option<T>> {
    match r {
        Err(
            Error::Type(_)
            | Error::RelationalTruth(_)
            | Error::NotImplemented(_)
            | Error::InvalidArgument(_),
        ) => Ok(None),
        r => r,
    }
}

/// Where a function of one real parameter can leave or enter the reals.
pub(crate) struct Shape {
    /// Polynomials whose real roots separate the branches.
    borders: Vec<Expr>,
    /// The function is real only where this is positive, or at a border.
    positive: Option<Expr>,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FancysetsImageIntervalContextInternal {
    /// `ImageSet(Lambda(n, f), base) & interval`, `None` if it has no form
    /// that is known to be right.
    fn image_in_interval(&self, s: &Expr, interval: &Expr) -> Result<Option<Expr>>;
    /// Whether every element of a base set is real.
    fn base_is_real(&self, base: &Expr) -> Result<bool>;
    /// The same with `f` and its parameter; `imaginary` if the elements that
    /// are not real may be removed first.
    fn image_in_interval_of(
        &self,
        s: &Expr,
        f: &Expr,
        n: &Expr,
        interval: &Expr,
        imaginary: bool,
    ) -> Result<Option<Expr>>;
    /// `{f(n) : n in base & parameters}`.
    fn image_of_part(
        &self,
        f: &Expr,
        n: &Expr,
        base: &Expr,
        parameters: &Expr,
    ) -> Result<Option<Expr>>;
    /// The real values of a logarithm or a root, `None` for other functions.
    fn real_values(&self, f: &Expr, n: &Expr, base: &Expr) -> Result<Option<Expr>>;
    /// The parameters for which `a*n + b` lies in an interval.
    fn affine_preimage(&self, f: &Expr, n: &Expr, iv: &Iv) -> Result<Option<Expr>>;
    /// The real parameters for which `f` lies in an interval, for functions
    /// that are continuous between finitely many borders.
    fn piecewise_preimage(&self, f: &Expr, n: &Expr, interval: &Expr) -> Result<Option<Expr>>;
    /// The borders of a rational function of `n`, or of such a function inside
    /// a logarithm, a root, or a function that is continuous on the real line.
    fn image_shape(&self, f: &Expr, n: &Expr) -> Result<Option<Shape>>;
    /// `(numerator, denominator)` as polynomials in `n` with real coefficients.
    fn rational_parts(&self, f: &Expr, n: &Expr) -> Option<(Expr, Expr)>;
    /// The real points where `f` has a finite end as its value.
    fn end_preimage(&self, f: &Expr, n: &Expr, end: &Expr) -> Result<Option<Vec<Expr>>>;
    /// Whether `f` lies in the interval at a point.
    fn lies_within(
        &self,
        f: &Expr,
        shape: &Shape,
        n: &Expr,
        at: &Expr,
        interval: &Expr,
    ) -> Result<Option<bool>>;
}

impl FancysetsImageIntervalContextInternal for crate::Context {
    fn image_in_interval(&self, s: &Expr, interval: &Expr) -> Result<Option<Expr>> {
        let (_, f) = self.lambda_parts(&s.args()[0])?;
        let n = self.lambda_variables(&s.args()[0])?[0].clone();
        undecided(self.image_in_interval_of(s, &f, &n, interval, true))
    }

    fn base_is_real(&self, base: &Expr) -> Result<bool> {
        Ok(match set_kind(base) {
            Some(Compound::Range) => true,
            Some(Compound::ConditionSet) => self.base_is_real(&base.args()[2])?,
            Some(Compound::Complement) => self.base_is_real(&base.args()[0])?,
            Some(Compound::Intersection) => {
                for part in base.args() {
                    if self.base_is_real(part)? {
                        return Ok(true);
                    }
                }
                false
            }
            Some(Compound::Union) => {
                for part in base.args() {
                    if !self.base_is_real(part)? {
                        return Ok(false);
                    }
                }
                true
            }
            _ => self.set_is_subset(base, &self.reals())? == Some(true),
        })
    }

    fn image_in_interval_of(
        &self,
        s: &Expr,
        f: &Expr,
        n: &Expr,
        interval: &Expr,
        imaginary: bool,
    ) -> Result<Option<Expr>> {
        let base = &s.args()[1];
        let iv = self.iv(interval).expect("interval");
        let mut parameters = undecided(self.affine_preimage(f, n, &iv))?;
        if parameters.is_none() && self.base_is_real(base)? {
            parameters = undecided(self.piecewise_preimage(f, n, interval))?;
            if parameters.is_none() && imaginary && facts(f).real() != Some(true) {
                let Some(real) = self.imageset_intersect(s, &self.reals())? else {
                    return Ok(None);
                };
                return match set_kind(&real) {
                    Some(Compound::EmptySet | Compound::FiniteSet) => {
                        self.intersect2(&real, interval).map(Some)
                    }
                    Some(Compound::ImageSet) if real != *s => {
                        let (_, f) = self.lambda_parts(&real.args()[0])?;
                        let n = self.lambda_variables(&real.args()[0])?[0].clone();
                        self.image_in_interval_of(&real, &f, &n, interval, false)
                    }
                    _ => Ok(None),
                };
            }
        }
        let Some(parameters) = parameters else {
            return Ok(None);
        };
        self.image_of_part(f, n, base, &parameters)
    }

    fn image_of_part(
        &self,
        f: &Expr,
        n: &Expr,
        base: &Expr,
        parameters: &Expr,
    ) -> Result<Option<Expr>> {
        let pieces = if is_kind(parameters, Compound::Union) {
            parameters.args().to_vec()
        } else {
            vec![parameters.clone()]
        };
        let lambda = self.lambda1(n, f)?;
        let mut images = vec![];
        for piece in &pieces {
            let mut part = self.intersect2(base, piece)?;
            match set_kind(&part) {
                Some(Compound::EmptySet) => continue,
                Some(Compound::Intersection) => return Ok(None),
                Some(Compound::Range) => {
                    let size = self.range_size(&part)?;
                    let few = matches!(
                        size.as_number(),
                        Some(Number::Integer(size))
                            if size.to_i64().is_some_and(|size| size <= MOST_LISTED)
                    );
                    if few {
                        let items = self.set_elements(&part)?;
                        part = self.finite_set(items, true)?;
                    }
                }
                _ => {}
            }
            images.push(self.imageset(&lambda, vec![part])?);
        }
        self.set_union(images, true).map(Some)
    }

    fn real_values(&self, f: &Expr, n: &Expr, base: &Expr) -> Result<Option<Expr>> {
        let real = || {
            if !matches!(self.image_shape(f, n)?, Some(shape) if shape.positive.is_some()) {
                return Ok(None);
            }
            match self.piecewise_preimage(f, n, &self.reals())? {
                Some(parameters) => self.image_of_part(f, n, base, &parameters),
                None => Ok(None),
            }
        };
        undecided(real())
    }

    fn affine_preimage(&self, f: &Expr, n: &Expr, iv: &Iv) -> Result<Option<Expr>> {
        let f = self.expand_(f);
        let slope = self.expr_coeff(&f, n);
        let offset = self.expand_(&self.sub(&f, &self.mul([slope.clone(), n.clone()])?)?);
        if self.free_symbols(&slope).contains(n)
            || self.free_symbols(&offset).contains(n)
            || facts(&offset).real() != Some(true)
        {
            return Ok(None);
        }
        let increasing = match (facts(&slope).positive(), facts(&slope).negative()) {
            (Some(true), _) => true,
            (_, Some(true)) => false,
            _ => return Ok(None),
        };
        let back = |end: &Expr| -> Result<Expr> {
            if facts(end).infinite() == Some(true) {
                return Ok(if crate::is_oo(end) == increasing {
                    self.oo()
                } else {
                    self.neg_oo()
                });
            }
            self.div(&self.sub(end, &offset)?, &slope)
        };
        let (start, end) = (back(&iv.start)?, back(&iv.end)?);
        if increasing {
            self.interval(&start, &end, iv.lo, iv.ro)
        } else {
            self.interval(&end, &start, iv.ro, iv.lo)
        }
        .map(Some)
    }

    fn piecewise_preimage(&self, f: &Expr, n: &Expr, interval: &Expr) -> Result<Option<Expr>> {
        let free = self.free_symbols(f);
        if free.len() != 1 || !free.contains(n) {
            return Ok(None);
        }
        let Some(shape) = self.image_shape(f, n)? else {
            return Ok(None);
        };
        let iv = self.iv(interval).expect("interval");
        // Between two neighbors of these, f is continuous and never equal to
        // an end, so that one sample decides.
        let mut cuts: Vec<Expr> = vec![];
        for border in &shape.borders {
            if !self.free_symbols(border).contains(n) {
                continue;
            }
            let roots = crate::ext::solve::solveset(self, border, n, &self.reals())?;
            match set_kind(&roots) {
                Some(Compound::EmptySet) => {}
                Some(Compound::FiniteSet) => cuts.extend(self.elements(&roots).iter().cloned()),
                _ => return Ok(None),
            }
        }
        for end in [&iv.start, &iv.end] {
            if facts(end).infinite() == Some(true) {
                continue;
            }
            let Some(points) = self.end_preimage(f, n, end)? else {
                return Ok(None);
            };
            cuts.extend(points);
        }
        let mut different: Vec<Expr> = vec![];
        for cut in cuts {
            if facts(&cut).real() != Some(true) {
                return Ok(None);
            }
            let mut known = false;
            for other in &different {
                match facts(&self.sub(&cut, other)?).zero() {
                    Some(zero) => known |= zero,
                    None => return Ok(None),
                }
            }
            if !known {
                different.push(cut);
            }
        }
        let mut cuts = different;
        self.sort_numbers(&mut cuts)?;
        let within = |at: &Expr| self.lies_within(f, &shape, n, at, interval);
        let mut pieces = vec![];
        for i in 0..=cuts.len() {
            let start = if i == 0 {
                self.neg_oo()
            } else {
                cuts[i - 1].clone()
            };
            let end = cuts.get(i).cloned().unwrap_or_else(|| self.oo());
            let sample = match (i == 0, i == cuts.len()) {
                (true, true) => self.zero(),
                (true, false) => self.sub(&end, &self.one())?,
                (false, true) => self.add([start.clone(), self.one()])?,
                (false, false) => {
                    self.div(&self.add([start.clone(), end.clone()])?, &self.int(2))?
                }
            };
            match within(&sample)? {
                Some(true) => pieces.push(self.interval(&start, &end, true, true)?),
                Some(false) => {}
                None => return Ok(None),
            }
            if i < cuts.len() {
                match within(&end)? {
                    Some(true) => pieces.push(self.finite_set(vec![end], true)?),
                    Some(false) => {}
                    None => return Ok(None),
                }
            }
        }
        self.set_union(pieces, true).map(Some)
    }

    fn image_shape(&self, f: &Expr, n: &Expr) -> Result<Option<Shape>> {
        if let Some((_, bottom)) = self.rational_parts(f, n) {
            return Ok(Some(Shape {
                borders: vec![bottom],
                positive: None,
            }));
        }
        // Peel real constants off: b + a*core.
        let mut core = f.clone();
        loop {
            let parts = match core.node() {
                Node::Add(..) => self.make_add_args(&core),
                Node::Mul(..) => self.make_mul_args(&core),
                _ => break,
            };
            let (with, without): (Vec<Expr>, Vec<Expr>) = parts
                .into_iter()
                .partition(|part| self.free_symbols(part).contains(n));
            if with.len() != 1 || without.iter().any(|part| facts(part).real() != Some(true)) {
                return Ok(None);
            }
            core = with.into_iter().next().expect("one part");
        }
        // Where the inner function is negative, its logarithm and its powers
        // with a rational exponent that is no integer are not real.
        let (inner, positive) = match core.node() {
            Node::Func(Func::Log, args) if args.len() == 1 => (args[0].clone(), true),
            // Real and continuous for every real argument.
            Node::Func(Func::Exp | Func::Sinh | Func::Tanh | Func::Asinh | Func::Atan, args)
                if args.len() == 1 =>
            {
                (args[0].clone(), false)
            }
            Node::Pow([base, exponent]) => {
                let (base, exponent) = (base.clone(), exponent.clone());
                if facts(&exponent).rational() == Some(true)
                    && facts(&exponent).integer() == Some(false)
                {
                    (base, true)
                } else if !self.free_symbols(&base).contains(n)
                    && facts(&base).positive() == Some(true)
                {
                    (exponent, false)
                } else {
                    return Ok(None);
                }
            }
            _ => return Ok(None),
        };
        // exp(2*pi*n) with an interval stays an intersection, as in SymPy.
        if matches!(core.node(), Node::Func(Func::Exp, _))
            && !crate::ext::polys::polys().rational_polynomial(
                self,
                &inner,
                std::slice::from_ref(n),
            )
        {
            return Ok(None);
        }
        let Some((top, bottom)) = self.rational_parts(&inner, n) else {
            return Ok(None);
        };
        Ok(Some(if positive {
            Shape {
                borders: vec![top, bottom],
                positive: Some(inner),
            }
        } else {
            Shape {
                borders: vec![bottom],
                positive: None,
            }
        }))
    }

    fn rational_parts(&self, f: &Expr, n: &Expr) -> Option<(Expr, Expr)> {
        let polys = crate::ext::polys::polys();
        let (top, bottom) = self.fraction(&polys.together(self, f), false);
        let polynomial = |e: &Expr| {
            polys.rational_polynomial(self, e, std::slice::from_ref(n))
                || self.make_add_args(&self.expand_(e)).iter().all(|term| {
                    let (with, without): (Vec<Expr>, Vec<Expr>) = self
                        .make_mul_args(term)
                        .into_iter()
                        .partition(|part| self.free_symbols(part).contains(n));
                    let power = match &with[..] {
                        [] => true,
                        [part] => {
                            let (base, exponent) = self.as_base_exp(part);
                            base == *n
                                && facts(&exponent).integer() == Some(true)
                                && facts(&exponent).positive() == Some(true)
                        }
                        _ => false,
                    };
                    power && without.iter().all(|part| facts(part).real() == Some(true))
                })
        };
        (polynomial(&top) && polynomial(&bottom)).then_some((top, bottom))
    }

    fn end_preimage(&self, f: &Expr, n: &Expr, end: &Expr) -> Result<Option<Vec<Expr>>> {
        let points = if self.rational_parts(f, n).is_some() {
            crate::ext::solve::solveset(self, &self.sub(f, end)?, n, &self.reals())?
        } else {
            let (g, points) = if facts(f).real() == Some(true) {
                crate::ext::solve::invert_real(self, f, end, n)?
            } else {
                crate::ext::solve::invert_complex(self, f, end, n, &self.complexes())?
            };
            if g != *n {
                return Ok(None);
            }
            points
        };
        if is_kind(&points, Compound::EmptySet) {
            return Ok(Some(vec![]));
        }
        // Several points: the intersection stays as it is, as in SymPy.
        if !is_finiteset(&points) || self.elements(&points).len() != 1 {
            return Ok(None);
        }
        let point = self.elements(&points)[0].clone();
        Ok(match facts(&point).real() {
            Some(true) => Some(vec![point]),
            Some(false) => Some(vec![]),
            None => None,
        })
    }

    fn lies_within(
        &self,
        f: &Expr,
        shape: &Shape,
        n: &Expr,
        at: &Expr,
        interval: &Expr,
    ) -> Result<Option<bool>> {
        if let Some(positive) = &shape.positive {
            let value = self.subs(positive, n, at)?;
            if facts(&value).negative() == Some(true) {
                return Ok(Some(false));
            }
        }
        let value = self.subs(f, n, at)?;
        if facts(&value).finite() == Some(false)
            || matches!(value.node(), Node::Special(crate::Special::NaN))
        {
            return Ok(Some(false));
        }
        Ok(fuzzy_bool(&self.set_contains(interval, &value)?))
    }
}
