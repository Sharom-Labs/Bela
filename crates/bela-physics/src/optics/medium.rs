//! Optical media (`medium.py`). A medium is given by its permittivity and
//! permeability (`MediumPP`) or by its refractive index alone (`MediumN`).
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};

/// The vacuum constants of `medium.py` in SI base units.
pub struct Vacuum<'a> {
    /// `speed_of_light.convert_to(meter/second)`.
    pub c: &'a Expr,
    pub e0: &'a Expr,
    pub u0: &'a Expr,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OpticsMediumContext {
    /// `Medium(name, permittivity, permeability, n)`: whether the medium
    /// is a `MediumPP` (else a `MediumN`) and its arguments after the name.
    fn optics_medium_new(
        &self,
        permittivity: Option<&Expr>,
        permeability: Option<&Expr>,
        n: Option<&Expr>,
        vacuum: &Vacuum<'_>,
    ) -> Result<(bool, Vec<Expr>)>;
    /// A property of a medium; `args` are its arguments after the name.
    fn optics_medium_property(
        &self,
        name: &str,
        pp: bool,
        args: &[Expr],
        c: &Expr,
    ) -> Result<Option<Expr>>;
}

impl OpticsMediumContext for crate::Context {
    fn optics_medium_new(
        &self,
        permittivity: Option<&Expr>,
        permeability: Option<&Expr>,
        n: Option<&Expr>,
        vacuum: &Vacuum<'_>,
    ) -> Result<(bool, Vec<Expr>)> {
        let other = |n: &Expr, known: &Expr| -> Result<Expr> {
            let c2 = self.pow(vacuum.c, &self.int(2))?;
            self.div(&self.pow(n, &self.int(2))?, &self.mul([c2, known.clone()])?)
        };
        match (permittivity, permeability, n) {
            (Some(eps), None, Some(n)) => Ok((true, vec![eps.clone(), other(n, eps)?])),
            (None, Some(mu), Some(n)) => Ok((true, vec![other(n, mu)?, mu.clone()])),
            (Some(_), Some(_), Some(_)) => Err(Error::InvalidArgument(
                "Specifying all of permittivity, permeability, and n is not allowed".into(),
            )),
            (None, None, Some(n)) => Ok((false, vec![n.clone()])),
            (Some(eps), Some(mu), None) => Ok((true, vec![eps.clone(), mu.clone()])),
            (None, None, None) => Ok((true, vec![vacuum.e0.clone(), vacuum.u0.clone()])),
            _ => Err(Error::InvalidArgument(
                "Arguments are underspecified. Either specify n or any two of permittivity, \
                 permeability, and n"
                    .into(),
            )),
        }
    }
    fn optics_medium_property(
        &self,
        name: &str,
        pp: bool,
        args: &[Expr],
        c: &Expr,
    ) -> Result<Option<Expr>> {
        let n = || -> Result<Expr> {
            if pp {
                self.mul([
                    c.clone(),
                    self.sqrt(&self.mul([args[0].clone(), args[1].clone()])?)?,
                ])
            } else {
                Ok(args[0].clone())
            }
        };
        let speed = || self.div(c, &n()?);
        Ok(Some(match name {
            "n" => n()?,
            "speed" => speed()?,
            "refractive_index" => self.div(c, &speed()?)?,
            "permittivity" if pp => args[0].clone(),
            "permeability" if pp => args[1].clone(),
            "intrinsic_impedance" if pp => self.sqrt(&self.div(&args[1], &args[0])?)?,
            _ => return Ok(None),
        }))
    }
}
