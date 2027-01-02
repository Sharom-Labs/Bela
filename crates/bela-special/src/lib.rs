//! The special functions of `sympy/functions/special/`: the error
//! functions and exponential, trigonometric and Fresnel integrals
//! (`error_functions.py`), the incomplete gamma functions
//! (`gamma_functions.py`), the incomplete beta functions
//! (`beta_functions.py`), `polylog`, `lerchphi`, `dirichlet_eta` and
//! `stieltjes` (`zeta_functions.py`), `hyper`, `meijerg` and `appellf1`
//! (`hyper.py`, `appellf1.py`), and the rest of `sympy/functions/special/`.
//! The polar helpers `exp_polar`, `polar_lift`, `periodic_argument`,
//! `principal_branch`, `unpolarify` and `sinc` (elementary in SymPy) are
//! the kernel's (`crate::build::polar`), as is the construction of `hyper`
//! and `meijerg` (`crate::build::hyper_node`).
//!
//! Each family's `eval`, `fdiff`, assumptions, rewrites and series
//! methods live in its submodule; this module dispatches to them, and
//! `install` registers the dispatch with the kernel
//! (`crate::ext::special_functions`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
//!
//! Function-class payloads staged for merging into the existing special owner.
//!
//! Step-A staging for the orthogonal special functions.
//! `core-peel orthopoly` merges this module into bela-special.
//!
//! Residual special-function algorithms, staged for the existing
//! `bela-special` crate by `core-peel special_leaves`.
//!
//! Step-A staging for specialized rewrite recipes.
#[allow(unused_imports)]
use crate::prelude::*;

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub(crate) mod bessel;
mod beta;
mod digamma;
mod elliptic;
pub(crate) mod error_functions;
mod factorials;
pub(crate) mod facts;
mod gamma_inc;
pub(crate) mod hyper;
mod hyper_at_one;
mod install;
mod jacobi_elliptic;
mod lambertw;
mod mathieu;
mod multigamma;
mod owens_t;
mod rewrite;
mod series;
mod singularity;
mod spherical_harmonics;
mod tensor;
mod zeta;

pub use install::install;

// Moved down to the kernel (elementary in SymPy, or shared with it); the
// special functions keep naming them as before.
pub(crate) use crate::build::func_util as util;
pub(crate) use crate::build::polar;

use crate::expr::{Context, Expr, Func};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    /// `cls.eval(*args)` of a special function.
    fn eval_special(&self, f: Func, args: &[Expr]) -> Option<Expr>;
    /// `e.fdiff(i + 1)` of a special function, or `None` where SymPy raises
    /// `ArgumentIndexError` (the derivative then stays unevaluated).
    fn special_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr>;
    /// `f(*args)._eval_conjugate()`, or `None` for the default.
    fn special_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `f(*args)._eval_expand_func()`, or `None` where it has none (or it
    /// gives the function back).
    fn special_expand_func(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr>;
}

impl RootContextInternal for crate::Context {
    fn eval_special(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        use Func::*;
        if bela_core::build::memo::profile::is_native()
            && matches!(f, Erf | Ei | Si | Ci | LogIntegral)
        {
            return error_functions::native::evaluate(self, f, &args[0]);
        }
        match f {
            Erf | Erfc | Erfi | Erf2 | Erfinv | Erfcinv | Erf2inv | Erfs | Eis => {
                self.eval_erf_family(f, args)
            }
            Ei | Expint | LogIntegral | OffsetLogIntegral => self.eval_expint_family(f, args),
            Si | Ci | Shi | Chi => self.eval_trig_integral(f, &args[0]),
            Fresnels | Fresnelc => self.eval_fresnel(f, &args[0]),
            Lowergamma => self.eval_lowergamma(&args[0], &args[1]),
            Uppergamma => self.eval_uppergamma(&args[0], &args[1]),
            Betainc | BetaincRegularized => None,
            Polylog => self.eval_polylog(&args[0], &args[1]),
            Lerchphi => None,
            DirichletEta => self.eval_dirichlet_eta(&args[0], args.get(1)),
            Stieltjes => self.eval_stieltjes(&args[0], args.get(1)),
            Hyper => self.eval_hyper(args),
            Meijerg => None,
            Appellf1 => self.eval_appellf1(args),
            RiemannXi => self.eval_riemann_xi(&args[0]),
            LambertW => self.eval_lambertw(args),
            f if f.is_bessel() => self.eval_bessel(f, &args[0], &args[1]),
            Airyai | Airybi | Airyaiprime | Airybiprime => self.eval_airy(f, &args[0]),
            Marcumq => self.eval_marcumq(&args[0], &args[1], &args[2]),
            BesseliTractable | BesselkTractable => None,
            EllipticK | EllipticF | EllipticE | EllipticPi => self.eval_elliptic(f, args),
            JacobiSn | JacobiCn | JacobiDn | JacobiAmplitude => {
                jacobi_elliptic::special_value(self, f, &args[0], &args[1])
            }
            OwensT => owens_t::value(self, &args[0], &args[1]),
            Subfactorial => self.eval_subfactorial(&args[0]),
            Multigamma => self.eval_or_raise(self.eval_multigamma(&args[0], &args[1])),
            Mathieus | Mathieuc | Mathieusprime | Mathieucprime => {
                self.eval_mathieu(f, &args[0], &args[1], &args[2])
            }
            SingularityFunction => {
                self.eval_or_raise(self.eval_singularity(&args[0], &args[1], &args[2]))
            }
            LeviCivita => self.eval_levicivita(args),
            Digamma | Trigamma => Some(self.digamma_as_polygamma(f, &args[0])),
            Ynm => self.eval_ynm(&args[0], &args[1], &args[2], &args[3]),
            Znm => self.eval_znm(&args[0], &args[1], &args[2], &args[3]),
            _ => unreachable!("not a special function"),
        }
    }
    fn special_fdiff(&self, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
        use Func::*;
        match f {
            Erf | Erfc | Erfi | Erf2 | Erfinv | Erfcinv | Erf2inv | Erfs | Eis | Ei | Expint
            | LogIntegral | OffsetLogIntegral | Si | Ci | Shi | Chi | Fresnels | Fresnelc => {
                self.error_fdiff(e, f, a, i)
            }
            Lowergamma | Uppergamma => self.gamma_inc_fdiff(f, a, i),
            Betainc | BetaincRegularized => self.betainc_fdiff(f, a, i),
            Polylog | Lerchphi | DirichletEta | Stieltjes => self.zeta_fdiff(f, a, i),
            Hyper | Meijerg | Appellf1 => self.hyper_fdiff(e, f, a, i),
            LambertW => self.lambertw_fdiff(e, a, i),
            f if f.is_bessel() => self.bessel_fdiff(e, f, a, i),
            Airyai | Airybi | Airyaiprime | Airybiprime => self.airy_fdiff(f, &a[0], i),
            Marcumq => self.marcumq_fdiff(a, i),
            BesseliTractable | BesselkTractable => None,
            EllipticK | EllipticF | EllipticE | EllipticPi => self.elliptic_fdiff(f, a, i),
            JacobiSn | JacobiCn | JacobiDn | JacobiAmplitude => {
                jacobi_elliptic::fdiff(self, f, a, i)
            }
            OwensT => owens_t::fdiff(self, &a[0], &a[1], i),
            RiemannXi => None,
            Subfactorial | LeviCivita | Znm => None,
            Multigamma => self.multigamma_fdiff(e, a, i),
            Ynm => self.ynm_fdiff(a, i),
            Digamma | Trigamma => self.digamma_fdiff(f, &a[0], i),
            Mathieus | Mathieuc | Mathieusprime | Mathieucprime => self.mathieu_fdiff(f, a, i),
            SingularityFunction => self.singularity_fdiff(a, i),
            _ => unreachable!("not a special function"),
        }
    }
    fn special_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        use Func::*;
        let c = |x: &Expr| self.conjugate_(x);
        match f {
            Erf | Erfc | Erfi | Fresnels | Fresnelc => Some(self.func_(f, vec![c(&a[0])])),
            Erf2 => Some(self.func_(f, vec![c(&a[0]), c(&a[1])])),
            OwensT => owens_t::conjugate(self, &a[0], &a[1]),
            LogIntegral => {
                // Exclude values on the branch cut (-oo, 0).
                (crate::assume::facts(&a[0]).extended_negative() == Some(false))
                    .then(|| self.func_(f, vec![c(&a[0])]))
            }
            Lowergamma | Uppergamma => self.gamma_inc_conjugate(f, a),
            Polylog => self.polylog_conjugate(a),
            Hyper | Meijerg => self.hyper_conjugate(f, a),
            Betainc | BetaincRegularized => Some(self.betainc_conjugate(f, a)),
            f if f.is_bessel() => self.bessel_conjugate(f, a),
            Airyai | Airybi | Airyaiprime | Airybiprime => Some(self.func_(f, vec![c(&a[0])])),
            EllipticK | EllipticF | EllipticE | EllipticPi => self.elliptic_conjugate(f, a),
            Mathieus | Mathieuc | Mathieusprime | Mathieucprime => {
                Some(self.func_(f, a.iter().map(c).collect()))
            }
            Ynm => Some(self.ynm_conjugate(a)),
            Multigamma => Some(self.func_(f, vec![c(&a[0]), a[1].clone()])),
            _ => None,
        }
    }
    fn special_expand_func(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr> {
        use Func::*;
        match f {
            Erfc | Erfi | Erf2 => self.rewrite_special_to(e, Func::Erf),
            Expint => self.expint_expand_func(e, a),
            Lowergamma | Uppergamma => self.gamma_inc_expand_func(f, a),
            Polylog => self.polylog_expand_func(e, a),
            Lerchphi => self.lerchphi_expand_func(e, a),
            Hyper => self.hyper_expand_func(e, a),
            // meijerg._eval_expand_func: hyperexpand(self)
            Meijerg => {
                let r = self.hyperexpand_(e);
                (r != *e).then_some(r)
            }
            Ynm => self.ynm_expand_func(a),
            Digamma | Trigamma => {
                // polygamma(k, z).expand(func=True)
                let p = self.digamma_as_polygamma(f, &a[0]);
                let p = self.expand_func(&p, true).ok()?;
                Some(self.expand_(&p))
            }
            f if f.is_bessel() => self.bessel_expand_func(e, f, a),
            Airyai | Airybi | Airyaiprime | Airybiprime => {
                self.airy_expand_func(f, &a[0]).ok().flatten()
            }
            _ => None,
        }
    }
}

pub mod slim_ca1;

// From the kernel's `function_payloads` module.
#[path = "classes/class_rewrite.rs"]
mod class_rewrite;
#[path = "classes/comb_rewrite.rs"]
mod comb_rewrite;
#[path = "classes/distributions.rs"]
mod distributions;
mod expand;
pub mod gamma;
#[path = "classes/gamma_facts.rs"]
mod gamma_facts;
pub mod numbers;

use crate::assume::Fact;

use crate::error::Result;
use bela_core::rewrite::Target;

pub fn payload_eval(c: &Context, f: Func, a: &[Expr]) -> Option<Expr> {
    let x = a.first()?;
    match f {
        Func::Factorial => c.eval_factorial(x),
        Func::Factorial2 => c.eval_factorial2(x),
        Func::Binomial => c.eval_binomial(x, &a[1]),
        Func::RisingFactorial => c.eval_rf_ff(true, x, &a[1]),
        Func::FallingFactorial => c.eval_rf_ff(false, x, &a[1]),
        Func::Gamma => c.eval_gamma(x),
        Func::LogGamma => c.eval_loggamma(x),
        Func::Polygamma => c.eval_polygamma(x, &a[1]),
        Func::Zeta => c.eval_zeta(x, a.get(1)),
        Func::Beta => c.eval_beta(x, a.get(1)),
        Func::Catalan => c.eval_catalan(x),
        Func::Harmonic => c.eval_harmonic(x, a.get(1)),
        Func::Heaviside => c.eval_heaviside(x, &a[1]),
        Func::DiracDelta => c.eval_diracdelta(x, a.get(1)),
        f if f.is_comb_number() => c.eval_comb_number(f, a),
        f if f.is_nt_func() => c.eval_nt_func(f, a),
        _ => None,
    }
}

pub fn payload_fdiff(c: &Context, e: &Expr, f: Func, a: &[Expr], i: usize) -> Option<Expr> {
    match f {
        Func::Factorial
        | Func::Gamma
        | Func::LogGamma
        | Func::Binomial
        | Func::Beta
        | Func::Catalan => Some(c.gamma_fdiff(e, f, a, i)),
        Func::Polygamma | Func::Zeta if i != 0 => Some(c.gamma_fdiff(e, f, a, i)),
        Func::Heaviside if i == 0 => Some(c.func_(Func::DiracDelta, vec![a[0].clone()])),
        Func::DiracDelta if i == 0 => {
            let k = a
                .get(1)
                .map_or_else(|| c.one(), |k| c.add_(vec![k.clone(), c.one()]));
            Some(c.func_(Func::DiracDelta, vec![a[0].clone(), k]))
        }
        Func::Harmonic if i == 0 => {
            let m = a.get(1).cloned().unwrap_or_else(|| c.one());
            let z = c.func_(
                Func::Zeta,
                vec![
                    c.add_(vec![m.clone(), c.one()]),
                    c.add_(vec![a[0].clone(), c.one()]),
                ],
            );
            Some(c.mul_(vec![m, z]))
        }
        _ => None,
    }
}

pub fn payload_fact(c: &Context, f: Func, a: &[Expr], fact: Fact) -> Option<Option<bool>> {
    if f.is_comb_number() {
        numbers::facts::fact(c, f, a, fact)
    } else {
        gamma_facts::gamma_family(c, f, a, fact)
    }
}

pub fn payload_expand(c: &Context, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr> {
    match f {
        Func::Gamma => Some(c.gamma_expand_func(&a[0])),
        Func::Polygamma => c.polygamma_expand_func(&a[0], &a[1]),
        Func::LogGamma => c.loggamma_expand_func(e, &a[0]),
        Func::Binomial => c.binomial_expand_func(&a[0], &a[1]),
        Func::Beta => {
            let (x, y) = (&a[0], a.get(1)?);
            let g = |v: Expr| c.func_(Func::Gamma, vec![v]);
            let num = c.mul_(vec![g(x.clone()), g(y.clone())]);
            Some(c.div_(&num, &g(c.add_(vec![x.clone(), y.clone()]))))
        }
        Func::Zeta => c.zeta_expand_func(e, &a[0], a.get(1)),
        Func::Harmonic => c.harmonic_expand_func(a),
        _ => None,
    }
}

pub fn payload_modulo(c: &Context, n: &Expr, d: &Expr) -> Option<Expr> {
    c.partition_mod(n, d).or_else(|| c.combinatorial_mod(n, d))
}

pub fn payload_delta_expand(c: &Context, d: &Expr, x: &Expr) -> Result<Expr> {
    crate::ext::polys::polys().delta_expand_rule(c, d, x)
}

pub fn payload_conjugate(c: &Context, f: Func, a: &[Expr]) -> Option<Expr> {
    match f {
        Func::Gamma => Some(c.f1(Func::Gamma, &c.conjugate_(&a[0]))),
        Func::LogGamma => {
            let z = &a[0];
            // The logarithm's cut: the value there is the one from above.
            if crate::assume::facts(z).extended_negative() != Some(false) {
                return None;
            }
            Some(c.f1(Func::LogGamma, &c.conjugate_(z)))
        }
        Func::Beta => {
            let y = a.get(1).unwrap_or(&a[0]);
            Some(c.func_(Func::Beta, vec![c.conjugate_(&a[0]), c.conjugate_(y)]))
        }
        _ => None,
    }
}

pub fn payload_rewrite(
    c: &Context,
    e: &Expr,
    f: Func,
    a: &[Expr],
    t: Target,
) -> Result<Option<Expr>> {
    c.function_payload_rewrite(e, f, a, t)
}

mod numeric_dispatch;
pub use numeric_dispatch::{payload_evalf, payload_mpmath};

mod numeric_payloads;

// From the kernel's `orthopoly` module.
pub mod polynomials;

// From the kernel's `special_leaves` module.
pub mod bsplines;

// From the kernel's `rewrite_payloads` module.
pub mod rewrite_recipes;
