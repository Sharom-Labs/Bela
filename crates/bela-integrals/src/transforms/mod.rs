//! Integral transforms (`sympy/integrals/transforms.py`): the unevaluated
//! `IntegralTransform` functions (`MellinTransform(f, x, s)`, ...) and
//! `IntegralTransform.doit`, which handles linearity and leaves the rest
//! to each transform's `_compute_transform`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod fourier;
pub(crate) mod gamma;
pub(crate) mod inverse_mellin;
pub(crate) mod laplace;
pub(crate) mod mellin;
pub mod z_transform;

pub use inverse_mellin::{contour_c, none_sentinel};
pub use laplace::{laplace_correspondence, laplace_initial_conds};

use super::{has, has_node, is_integral};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};

/// The `NotImplemented` message prefix of `IntegralTransformError`.
pub const TRANSFORM_ERROR: &str = "IntegralTransformError: ";

/// The exceptions of the transform machinery.
pub(crate) enum TErr {
    /// `IntegralTransformError(transform, function, msg)`.
    Transform(&'static str, String),
    /// `MellinTransformStripError` (a `ValueError`).
    Strip,
    Err(Error),
}
impl From<Error> for TErr {
    fn from(e: Error) -> Self {
        TErr::Err(e)
    }
}
impl From<TErr> for Error {
    fn from(e: TErr) -> Self {
        match e {
            TErr::Transform(name, m) => Error::NotImplemented(format!(
                "{TRANSFORM_ERROR}{name} Transform could not be computed: {m}."
            )),
            TErr::Strip => Error::InvalidArgument("Pole inside critical strip?".into()),
            TErr::Err(e) => e,
        }
    }
}
pub(crate) type TResult<T> = std::result::Result<T, TErr>;

pub(crate) fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}
pub(crate) fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}
/// `bool(relational)`: a TypeError unless it evaluated.
pub(crate) fn relational_truth(e: &Expr) -> TResult<bool> {
    if is_true(e) {
        Ok(true)
    } else if is_false(e) {
        Ok(false)
    } else {
        Err(TErr::Err(Error::RelationalTruth(e.clone())))
    }
}

/// `F.has(Integral)`.
pub(crate) fn has_integral(e: &Expr) -> bool {
    has_node(e, is_integral)
}

/// The integrator of a Mellin transform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Integrator {
    /// `_default_integrator`: `integrate(f, (x, 0, oo))`.
    #[default]
    Default,
    /// `my_integrator` of meijerint's `_rewrite_single`.
    Meijer,
}

/// The hints of `IntegralTransform.doit` (`None`: not passed).
#[derive(Clone, Debug, Default)]
pub struct Hints {
    pub simplify: Option<bool>,
    pub noconds: Option<bool>,
    pub needeval: Option<bool>,
    pub as_meijerg: Option<bool>,
    pub integrator: Integrator,
}

/// A transform's value: the result, possibly with a convergence condition
/// (`(F, cond)`) or a fundamental strip and auxiliary conditions
/// (`(F, (a, b), cond)`).
#[derive(Clone, Debug)]
pub enum Value {
    Plain(Expr),
    Cond(Expr, Expr),
    Strip(Expr, (Expr, Expr), Expr),
    /// A Laplace transform's `(F, plane, cond)`.
    Plane(Expr, Expr, Expr),
}
impl Value {
    pub fn result(&self) -> &Expr {
        match self {
            Value::Plain(e) | Value::Cond(e, _) | Value::Strip(e, _, _) | Value::Plane(e, _, _) => {
                e
            }
        }
    }
}

/// `cls._name`.
pub(crate) fn transform_name(f: Func) -> &'static str {
    match f {
        Func::MellinTransform => "Mellin",
        Func::InverseMellinTransform => "Inverse Mellin",
        Func::FourierTransform => "Fourier",
        Func::InverseFourierTransform => "Inverse Fourier",
        Func::SineTransform => "Sine",
        Func::InverseSineTransform => "Inverse Sine",
        Func::CosineTransform => "Cosine",
        Func::InverseCosineTransform => "Inverse Cosine",
        Func::HankelTransform => "Hankel",
        Func::InverseHankelTransform => "Inverse Hankel",
        Func::LaplaceTransform => "Laplace",
        Func::InverseLaplaceTransform => "Inverse Laplace",
        _ => unreachable!("not a transform"),
    }
}

/// `InverseMellinTransform.fundamental_strip`: `None` for the sentinel.
fn strip_end(c: &Context, e: &Expr) -> Option<Expr> {
    (*e != inverse_mellin::none_sentinel(c, Func::InverseMellinTransform)).then(|| e.clone())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TransformsContext {
    /// `T.doit(**hints)` for an integral transform `T` (a `Node::Func`
    /// whose head [`Func::is_transform`]).
    fn transform_doit(&self, e: &Expr, hints: &Hints) -> Result<Value>;
}

impl TransformsContext for crate::Context {
    fn transform_doit(&self, e: &Expr, hints: &Hints) -> Result<Value> {
        let Node::Func(f, args) = e.node() else {
            return Err(Error::Type("not an integral transform".into()));
        };
        if !f.is_transform() {
            return Err(Error::Type("not an integral transform".into()));
        }
        Ok(self.transform_doit_(*f, args, hints)?)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsContextInternal {
    /// `_simplify(expr, doit)`.
    fn transform_simplify(&self, e: &Expr, doit: bool) -> Result<Expr>;
    fn transform_doit_(&self, f: Func, args: &[Expr], hints: &Hints) -> TResult<Value>;
    /// `_collapse_extra(extra)` (`MellinTransform`'s for strips).
    fn transform_collapse_extra(
        &self,
        f: Func,
        conds: Vec<Expr>,
        strips: Vec<((Expr, Expr), Expr)>,
    ) -> TResult<Value>;
    /// `_compute_transform(f, x, s, **hints)`.
    fn transform_compute(&self, f: Func, args: &[Expr], hints: &Hints) -> TResult<Value>;
}

impl TransformsContextInternal for crate::Context {
    fn transform_simplify(&self, e: &Expr, doit: bool) -> Result<Expr> {
        if !doit {
            return Ok(e.clone());
        }
        let e = self.piecewise_fold(e, None)?;
        let e = self.powdenest_opts(&e, false, true)?;
        self.simplify(&e, Default::default())
    }
    fn transform_doit_(&self, f: Func, args: &[Expr], hints: &Hints) -> TResult<Value> {
        match f {
            // HankelTypeTransform.doit: `_compute_transform` alone.
            Func::HankelTransform | Func::InverseHankelTransform => {
                return self.transform_compute(f, args, hints);
            }
            // LaplaceTransform.doit / InverseLaplaceTransform.doit
            Func::LaplaceTransform => {
                let simplify = hints.simplify.unwrap_or(false);
                let (r, p, c) = self.laplace_transform_(&args[0], &args[1], &args[2], simplify)?;
                return Ok(if hints.noconds.unwrap_or(true) {
                    Value::Plain(r)
                } else {
                    Value::Plane(r, p, c)
                });
            }
            Func::InverseLaplaceTransform => {
                let simplify = hints.simplify.unwrap_or(false);
                let plane = (args[3] != none_sentinel(self, Func::InverseLaplaceTransform))
                    .then(|| args[3].clone());
                let (r, c) = self.inverse_laplace_transform_(
                    &args[0],
                    &args[1],
                    &args[2],
                    plane.as_ref(),
                    simplify,
                    true,
                )?;
                return Ok(if hints.noconds.unwrap_or(true) {
                    Value::Plain(r)
                } else {
                    Value::Cond(r, c)
                });
            }
            _ => {}
        }
        let needeval = hints.needeval.unwrap_or(false);
        let simplify = hints.simplify.unwrap_or(true);
        let mut hints = Hints {
            needeval: None,
            simplify: Some(simplify),
            ..hints.clone()
        };
        let (fun, x) = (&args[0], &args[1]);

        // _try_directly
        let try_directly = !has_node(fun, |n| matches!(n.node(), Node::Apply(..)) && has(n, x));
        let mut t = None;
        if try_directly {
            match self.transform_compute(f, args, &hints) {
                Ok(v) => t = Some(v),
                Err(TErr::Transform(..)) => {}
                Err(e) => return Err(e),
            }
        }
        let fun = if matches!(fun.node(), Node::Add(_)) {
            fun.clone()
        } else {
            self.expand_mul_(fun)
        };
        if let Some(t) = t {
            return Ok(t);
        }

        if matches!(fun.node(), Node::Add(_)) {
            hints.needeval = Some(needeval);
            let mut ress = vec![];
            let mut conds = vec![];
            let mut strips = vec![];
            for term in crate::order::sympy_args(&fun).iter() {
                let mut a = args.to_vec();
                a[0] = term.clone();
                match self.transform_doit_(f, &a, &hints)? {
                    Value::Plain(r) => ress.push(r),
                    Value::Cond(r, c) => {
                        ress.push(r);
                        conds.push(c);
                    }
                    Value::Strip(r, s, c) => {
                        ress.push(r);
                        strips.push((s, c));
                    }
                    Value::Plane(..) => unreachable!("Laplace transforms have their own doit"),
                }
            }
            let res = self.add_(ress);
            let res = if simplify {
                self.simplify(&res, Default::default())?
            } else {
                res
            };
            if conds.is_empty() && strips.is_empty() {
                return Ok(Value::Plain(res));
            }
            match self.transform_collapse_extra(f, conds, strips) {
                Ok(Value::Strip(_, s, c)) => return Ok(Value::Strip(res, s, c)),
                Ok(Value::Cond(_, c)) => return Ok(Value::Cond(res, c)),
                Ok(Value::Plain(_) | Value::Plane(..)) => unreachable!(),
                Err(TErr::Transform(..)) => {}
                Err(e) => return Err(e),
            }
        }

        if needeval {
            return Err(TErr::Transform(transform_name(f), "needeval".into()));
        }

        // The held transform uses `as_coeff_mul(x)`. An atomic Float is
        // not a rational coefficient: only its sign can come outside.
        let (coeff, rest) = if matches!(fun.as_number(), Some(crate::number::Number::Float(_))) {
            if crate::assume::facts(&fun).negative() == Some(true) {
                (self.int(-1), self.neg_(&fun))
            } else {
                (self.one(), fun)
            }
        } else {
            self.as_independent(&fun, std::slice::from_ref(x), Some(false))
        };
        let mut a = args.to_vec();
        a[0] = rest;
        Ok(Value::Plain(
            self.mul_(vec![coeff, self.func_unevaluated(f, &a)?]),
        ))
    }
    fn transform_collapse_extra(
        &self,
        f: Func,
        conds: Vec<Expr>,
        strips: Vec<((Expr, Expr), Expr)>,
    ) -> TResult<Value> {
        let zero = self.zero();
        if f == Func::MellinTransform {
            let mut a = vec![];
            let mut b = vec![];
            let mut cond = vec![];
            for ((sa, sb), c) in strips {
                a.push(sa);
                b.push(sb);
                cond.push(c);
            }
            let lo = self.func(Func::Max, &a)?;
            let hi = self.func(Func::Min, &b)?;
            let cond = self.and_or(true, cond)?;
            let empty = is_true(&self.relational(Compound::GreaterThan, &lo, &hi)?);
            if empty || is_false(&cond) {
                return Err(TErr::Transform("Mellin", "no combined convergence.".into()));
            }
            return Ok(Value::Strip(zero, (lo, hi), cond));
        }
        let cond = self.and_or(true, conds)?;
        if is_false(&cond) {
            return Err(TErr::Transform(transform_name(f), String::new()));
        }
        Ok(Value::Cond(zero, cond))
    }
    fn transform_compute(&self, f: Func, args: &[Expr], hints: &Hints) -> TResult<Value> {
        let noconds = hints.noconds;
        let simplify = hints.simplify.unwrap_or(true);
        let (fun, x, k) = (&args[0], &args[1], &args[2]);
        let value = match f {
            Func::MellinTransform => {
                let (r, strip, aux) =
                    self.mellin_transform_(fun, x, k, hints.integrator, simplify)?;
                if noconds.unwrap_or(false) {
                    return Ok(Value::Plain(r));
                }
                return Ok(Value::Strip(r, strip, aux));
            }
            Func::InverseMellinTransform => {
                let strip = (strip_end(self, &args[3]), strip_end(self, &args[4]));
                self.inverse_mellin_compute(fun, x, k, &strip, hints.as_meijerg.unwrap_or(false))?
            }
            Func::FourierTransform | Func::InverseFourierTransform => {
                self.fourier_transform_(f, fun, x, k, simplify)?
            }
            Func::SineTransform
            | Func::InverseSineTransform
            | Func::CosineTransform
            | Func::InverseCosineTransform => {
                self.sine_cosine_transform_(f, fun, x, k, simplify)?
            }
            Func::HankelTransform | Func::InverseHankelTransform => {
                self.hankel_transform_(f, fun, x, k, &args[3], simplify)?
            }
            _ => unreachable!("handled by transform_doit_"),
        };
        // `@_noconds_(True)`
        Ok(if noconds.unwrap_or(true) {
            Value::Plain(value.0)
        } else {
            Value::Cond(value.0, value.1)
        })
    }
}
