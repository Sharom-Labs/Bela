//! Transverse waves (`waves.py`). A `TWave` has the arguments
//! `(amplitude, frequency, phase, time_period, n)`.
use crate::expr::{Func, Special};
use crate::function::FunctionHead;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};

/// The arguments of a `TWave`.
pub type TWaveArgs = [Expr; 5];

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OpticsWavesContext {
    /// `TWave(amplitude, frequency=None, phase=0, time_period=None,
    /// n=Symbol('n'))`: its arguments.
    fn optics_twave_args(
        &self,
        amplitude: &Expr,
        frequency: Option<&Expr>,
        phase: &Expr,
        time_period: Option<&Expr>,
        n: &Expr,
    ) -> Result<TWaveArgs>;
    /// A property of a `TWave` by name; `c` is the speed of light.
    fn optics_twave_property(&self, name: &str, w: &[Expr], c: &Expr) -> Result<Expr>;
    /// `w1 + w2`: the arguments `(amplitude, frequency, phase)` of the
    /// superposed wave.
    fn optics_twave_add(&self, a: &[Expr], b: &[Expr], c: &Expr) -> Result<[Expr; 3]>;
    /// `w * other` for a `Number` (else `None`): the new arguments.
    fn optics_twave_scale(&self, w: &[Expr], other: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `w.rewrite(target)` for `sin`, `cos`, `exp` and `'pde'`.
    fn optics_twave_rewrite(&self, target: &str, w: &[Expr], c: &Expr) -> Result<Expr>;
}

impl OpticsWavesContext for crate::Context {
    fn optics_twave_args(
        &self,
        amplitude: &Expr,
        frequency: Option<&Expr>,
        phase: &Expr,
        time_period: Option<&Expr>,
        n: &Expr,
    ) -> Result<TWaveArgs> {
        let recip = |e: &Expr| self.div(&self.one(), e);
        let (frequency, time_period) = match (frequency, time_period) {
            (None, None) => {
                return Err(Error::InvalidArgument(
                    "Either frequency or time period is needed.".into(),
                ));
            }
            (Some(f), Some(t)) => {
                if *f != recip(t)? {
                    return Err(Error::InvalidArgument(
                        "frequency and time_period should be consistent.".into(),
                    ));
                }
                (f.clone(), t.clone())
            }
            (Some(f), None) => (f.clone(), recip(f)?),
            (None, Some(t)) => (recip(t)?, t.clone()),
        };
        Ok([
            amplitude.clone(),
            frequency,
            phase.clone(),
            time_period,
            n.clone(),
        ])
    }
    fn optics_twave_property(&self, name: &str, w: &[Expr], c: &Expr) -> Result<Expr> {
        let (frequency, n) = (&w[1], &w[4]);
        let two_pi = || self.mul([self.int(2), self.special(Special::Pi)]);
        let wavelength = || self.div(c, &self.mul([frequency.clone(), n.clone()])?);
        match name {
            "wavelength" => wavelength(),
            "speed" => self.mul([wavelength()?, frequency.clone()]),
            "angular_velocity" => self.mul([two_pi()?, frequency.clone()]),
            "wavenumber" => self.div(&two_pi()?, &wavelength()?),
            _ => Err(Error::Attribute(format!(
                "'TWave' object has no attribute '{name}'"
            ))),
        }
    }
    fn optics_twave_add(&self, a: &[Expr], b: &[Expr], c: &Expr) -> Result<[Expr; 3]> {
        let wl = |w: &[Expr]| self.optics_twave_property("wavelength", w, c);
        if a[1] != b[1] || wl(a)? != wl(b)? {
            return Err(Error::NotImplemented(
                "Interference of waves with different frequencies has not been implemented.".into(),
            ));
        }
        let (a1, p1, a2, p2) = (&a[0], &a[2], &b[0], &b[2]);
        let f = |g: Func, e: &Expr| self.func(g, std::slice::from_ref(e));
        let two = self.int(2);
        let amplitude = self.sqrt(&self.add([
            self.pow(a1, &two)?,
            self.pow(a2, &two)?,
            self.mul([
                two.clone(),
                a1.clone(),
                a2.clone(),
                f(Func::Cos, &self.sub(p1, p2)?)?,
            ])?,
        ])?)?;
        let y = self.add([
            self.mul([a1.clone(), f(Func::Sin, p1)?])?,
            self.mul([a2.clone(), f(Func::Sin, p2)?])?,
        ])?;
        let x = self.add([
            self.mul([a1.clone(), f(Func::Cos, p1)?])?,
            self.mul([a2.clone(), f(Func::Cos, p2)?])?,
        ])?;
        let phase = self.func(Func::Atan2, &[y, x])?;
        Ok([amplitude, a[1].clone(), phase])
    }
    fn optics_twave_scale(&self, w: &[Expr], other: &Expr) -> Result<Option<Vec<Expr>>> {
        if other.as_number().is_none() {
            return Ok(None);
        }
        let mut args = w.to_vec();
        args[0] = self.mul([w[0].clone(), other.clone()])?;
        Ok(Some(args))
    }
    fn optics_twave_rewrite(&self, target: &str, w: &[Expr], c: &Expr) -> Result<Expr> {
        let (amplitude, phase) = (&w[0], &w[2]);
        let (x, t) = (self.symbol("x"), self.symbol("t"));
        let travel = || -> Result<Expr> {
            let k = self.optics_twave_property("wavenumber", w, c)?;
            let omega = self.optics_twave_property("angular_velocity", w, c)?;
            self.add([
                self.mul([k, x.clone()])?,
                self.neg(&self.mul([omega, t.clone()])?)?,
                phase.clone(),
            ])
        };
        match target {
            "sin" => {
                let half_pi = self.div(&self.special(Special::Pi), &self.int(2))?;
                let arg = self.add([travel()?, half_pi])?;
                let s = self.func_unevaluated(Func::Sin, &[arg])?;
                self.mul([amplitude.clone(), s])
            }
            "cos" => self.mul([amplitude.clone(), self.func(Func::Cos, &[travel()?])?]),
            "exp" => {
                let arg = self.mul([self.imaginary_unit(), travel()?])?;
                self.mul([amplitude.clone(), self.func(Func::Exp, &[arg])?])
            }
            "pde" => {
                let (mu, epsilon) = (self.symbol("mu"), self.symbol("epsilon"));
                let e = self.apply(&FunctionHead::undefined("E", &[])?, &[x.clone(), t.clone()])?;
                let dx = self.derivative(&e, &[(x, self.int(2))], false)?;
                let dt = self.derivative(&e, &[(t, self.int(2))], false)?;
                self.add([dx, self.mul([mu, epsilon, dt])?])
            }
            _ => Err(Error::NotImplemented(target.into())),
        }
    }
}
