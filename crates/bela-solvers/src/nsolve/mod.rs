//! `nsolve` from `sympy/solvers/solvers.py`: a numerical root by mpmath's
//! `findroot` (`Secant` in one dimension, `MDNewton` with the symbolic
//! Jacobian for systems). The functions are evaluated with `evalf` at
//! the working precision where SymPy lambdifies them to mpmath.
#[allow(unused_imports)]
use crate::prelude::*;

mod domain;
mod findroot;
mod lu;
mod mpnum;
mod scalar;

use bela_mp::mpf::{self as mp, Mpf, Rnd};

pub use findroot::FindRootOpts;
use findroot::{findroot_mdnewton, findroot_secant};
use mpnum::MpN;

use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::hash::ExprMap;

/// The solvers of `findroot`'s `str2solver`.
const SOLVERS: [&str; 12] = [
    "newton", "secant", "mnewton", "halley", "muller", "bisect", "illinois", "pegasus", "anderson",
    "ridder", "anewton", "mdnewton",
];

/// What `nsolve` was given, its arguments interpreted.
pub struct NsolveArgs {
    /// The equations (differences for `Eq`).
    pub f: Vec<Expr>,
    /// The variables, `None` for one equation given without them.
    pub fargs: Option<Vec<Expr>>,
    /// The starting point(s).
    pub x0: Vec<Expr>,
    /// The equations came as a list or matrix (the multidimensional path).
    pub system: bool,
    /// `mpmath.mp.prec`.
    pub prec: i64,
    pub solver: Option<String>,
    pub tol: Option<Expr>,
    pub maxsteps: Option<usize>,
    pub verify: bool,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NsolveContext {
    /// `nsolve(*args, **kwargs)`: the root, one value per variable.
    fn nsolve(&self, a: &NsolveArgs) -> Result<Vec<Expr>>;
}

impl NsolveContext for crate::Context {
    fn nsolve(&self, a: &NsolveArgs) -> Result<Vec<Expr>> {
        let wp = a.prec + 20;
        let solver = a.solver.as_deref().unwrap_or("secant");
        if !SOLVERS.contains(&solver) {
            return Err(Error::InvalidArgument("could not recognize solver".into()));
        }
        let tol = match &a.tol {
            Some(t) => match self.mp_convert(t, wp)? {
                MpN::R(m) => Some(m),
                MpN::C(_) => return Err(Error::Type("tol must be real".into())),
            },
            None => None,
        };
        let opts = FindRootOpts {
            tol,
            maxsteps: a.maxsteps,
            verify: a.verify,
        };
        let x0 =
            a.x0.iter()
                .map(|x| self.mp_convert(x, wp))
                .collect::<Result<Vec<_>>>()?;
        if !a.system {
            let f = &a.f[0];
            if matches!(f.node(), Node::Compound(k, _) if k.is_relational()) {
                return Err(Error::Type("nsolve cannot accept inequalities".into()));
            }
            let syms = self.free_symbols(f);
            let fargs = match &a.fargs {
                Some(v) => v.clone(),
                None => match syms.iter().next() {
                    Some(s) => vec![s.clone()],
                    None => return Err(Error::Key("'pop from an empty set'".into())),
                },
            };
            if !(syms.len() == 1 && fargs.first().is_some_and(|s| syms.contains(s))) {
                return Err(Error::InvalidArgument(
                    "\nexpected a one-dimensional and numerical function".into(),
                ));
            }
            let x = &fargs[0];
            let vars = std::slice::from_ref(x);
            let eval = |e: &Expr, v: &MpN| self.mp_eval(e, vars, std::slice::from_ref(v), wp);
            let fun = |v: &MpN| eval(f, v);
            // Keep derivative computation lazy across all starts.
            let first = std::cell::OnceCell::new();
            let second = std::cell::OnceCell::new();
            let derivative = || first.get_or_init(|| crate::diff::diff(f, x));
            let df = |v: &MpN| eval(derivative().as_ref().map_err(Clone::clone)?, v);
            let d2f = |v: &MpN| {
                let e = second.get_or_init(|| {
                    crate::diff::diff(derivative().as_ref().map_err(Clone::clone)?, x)
                });
                eval(e.as_ref().map_err(Clone::clone)?, v)
            };
            let retry = !matches!(
                solver,
                "bisect" | "illinois" | "pegasus" | "anderson" | "ridder"
            );
            let roots = domain::solve(self, &x0, vars, &a.f, &opts, wp, retry, |start| {
                if solver != "secant" {
                    return scalar::findroot(solver, &fun, &df, &d2f, start, &opts, wp)
                        .map(|root| vec![root]);
                }
                let mut root = findroot_secant(&fun, start, &opts, wp)?;
                if a.tol.is_none()
                    && a.verify
                    && let Ok(Some(better)) = self.multiple_root(f, x, &root, wp)
                {
                    root = better;
                }
                Ok(vec![root])
            })?;
            return roots.iter().map(|r| self.mp_to_expr(r, a.prec)).collect();
        }
        let fargs = a.fargs.clone().unwrap_or_default();
        if fargs.len() > a.f.len() {
            return Err(Error::NotImplemented(
                "\nneed at least as many equations as variables".into(),
            ));
        }
        let jac: Vec<Vec<Expr>> =
            a.f.iter()
                .map(|fi| fargs.iter().map(|x| crate::diff::diff(fi, x)).collect())
                .collect::<Result<_>>()?;
        let fun = |v: &[MpN]| -> Result<Vec<MpN>> {
            a.f.iter()
                .map(|fi| self.mp_eval(fi, &fargs, v, wp))
                .collect()
        };
        let jfun = |v: &[MpN]| -> Result<Vec<Vec<MpN>>> {
            jac.iter()
                .map(|row| row.iter().map(|e| self.mp_eval(e, &fargs, v, wp)).collect())
                .collect()
        };
        let r = domain::solve(self, &x0, &fargs, &a.f, &opts, wp, true, |start| {
            findroot_mdnewton(&fun, &jfun, start, &opts, wp)
        })?;
        r.iter().map(|x| self.mp_to_expr(x, a.prec)).collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NsolveContextInternal {
    /// `ctx.convert(x)` of a number at `wp` bits.
    fn mp_convert(&self, x: &Expr, wp: i64) -> Result<MpN>;
    fn has_imag_unit(&self, x: &Expr) -> bool;
    /// The root of `f` near `at`, if it is a multiple one: there the function
    /// is tiny also at a distance, and the secant method stops early. `None`
    /// when `at` is accurate, or no better value is found.
    fn multiple_root(&self, f: &Expr, x: &Expr, at: &MpN, wp: i64) -> Result<Option<MpN>>;
    /// The SymPy number of an mpmath one (`Expr._from_mpmath(x, prec)`).
    fn mp_to_expr(&self, x: &MpN, prec: i64) -> Result<Expr>;
    /// `f(*vals)` as the lambdified function computes it: `f` evaluated
    /// at the values, complex when a value is.
    fn mp_eval(&self, f: &Expr, vars: &[Expr], vals: &[MpN], wp: i64) -> Result<MpN>;
}

impl NsolveContextInternal for crate::Context {
    fn mp_convert(&self, x: &Expr, wp: i64) -> Result<MpN> {
        let (re, im) = self.evalf_complex(x, wp).ok_or_else(|| {
            Error::Type(format!(
                "cannot create mpf from {}",
                crate::display::to_str(x)
            ))
        })?;
        Ok(if im.is_zero() && !self.has_imag_unit(x) {
            MpN::R(re)
        } else {
            MpN::C((re, im))
        })
    }
    fn has_imag_unit(&self, x: &Expr) -> bool {
        crate::util::has_where(x, |e| {
            matches!(e.node(), Node::Special(crate::expr::Special::ImaginaryUnit))
        })
    }
    fn multiple_root(&self, f: &Expr, x: &Expr, at: &MpN, wp: i64) -> Result<Option<MpN>> {
        // Newton's method for f/f' removes the multiplicity at a root.
        // Refine only while the residual strictly improves.
        let first = crate::diff::diff(f, x)?;
        let second = crate::diff::diff(&first, x)?;
        let bound = |root: &MpN| {
            let scale = mpnum::max(&Mpf::one(), &root.abs(wp)).clone();
            mp::mpf_mul(&mpnum::pow2(16 - wp), &scale, wp, Rnd::Nearest)
        };
        let mut root = at.clone();
        let mut previous = None;
        for step in 0..60 {
            crate::interrupt::check()?;
            let value = |e: &Expr| {
                self.mp_eval(e, std::slice::from_ref(x), std::slice::from_ref(&root), wp)
            };
            let (f0, f1) = (value(f)?, value(&first)?);
            if f0.is_zero() {
                return Ok((step > 0).then_some(root));
            }
            let residual = f0.abs(wp);
            if f1.is_zero() || previous.as_ref().is_some_and(|r| !mp::mpf_lt(&residual, r)) {
                return Ok(None);
            }
            previous = Some(residual);
            let below = f1.mul(&f1, wp).sub(&f0.mul(&value(&second)?, wp), wp);
            if below.is_zero() {
                return Ok(None);
            }
            let by = f0.mul(&f1, wp).div(&below, wp)?;
            if mp::mpf_lt(&f0.div(&f1, wp)?.abs(wp), &bound(&root)) {
                return Ok((step > 0 && mp::mpf_lt(&by.abs(wp), &bound(&root))).then_some(root));
            }
            root = root.sub(&by, wp);
        }
        Ok(None)
    }
    fn mp_to_expr(&self, x: &MpN, prec: i64) -> Result<Expr> {
        let fl = |m: &Mpf| self.float_mpf(mp::mpf_pos(m, prec, Rnd::Nearest), prec, true);
        Ok(match x {
            MpN::R(m) => fl(m),
            MpN::C((re, im)) => self.add([fl(re), self.mul([fl(im), self.imaginary_unit()])?])?,
        })
    }
    fn mp_eval(&self, f: &Expr, vars: &[Expr], vals: &[MpN], wp: i64) -> Result<MpN> {
        let mut map: ExprMap<Expr> = ExprMap::default();
        for (v, x) in vars.iter().zip(vals) {
            map.insert(v.clone(), self.mp_to_expr(x, wp)?);
        }
        let e = self.xreplace_one(f, &map);
        let (re, im) = self.evalf_complex(&e, wp).ok_or_else(|| {
            Error::Type(format!(
                "cannot create mpf from {}",
                crate::display::to_str(&e)
            ))
        })?;
        Ok(if im.is_zero() && !vals.iter().any(MpN::is_complex) {
            MpN::R(re)
        } else {
            MpN::C((re, im))
        })
    }
}
