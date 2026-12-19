//! Gaussian optics (`gaussopt.py`): ray transfer matrices, geometric rays
//! and Gaussian beam parameters.
use crate::assume::{Fact, ask};
use crate::build::expand::Hints;
use crate::expr::{Func, Special};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_polytools::prelude::PolyRationalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// The ray transfer matrices with a constructor of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayTransferKind {
    FreeSpace,
    FlatRefraction,
    CurvedRefraction,
    FlatMirror,
    CurvedMirror,
    ThinLens,
}

impl RayTransferKind {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "FreeSpace" => Self::FreeSpace,
            "FlatRefraction" => Self::FlatRefraction,
            "CurvedRefraction" => Self::CurvedRefraction,
            "FlatMirror" => Self::FlatMirror,
            "CurvedMirror" => Self::CurvedMirror,
            "ThinLens" => Self::ThinLens,
            _ => return None,
        })
    }

    /// The number of constructor arguments.
    pub fn arity(self) -> usize {
        match self {
            Self::FlatMirror => 0,
            Self::FreeSpace | Self::CurvedMirror | Self::ThinLens => 1,
            Self::FlatRefraction => 2,
            Self::CurvedRefraction => 3,
        }
    }
}

/// The arguments of a `BeamParameter`: `(wavelen, z, z_r, n)`.
pub type BeamArgs = [Expr; 4];

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OpticsGaussoptContext {
    /// The elements `A, B, C, D` of a named ray transfer matrix.
    fn optics_ray_transfer(&self, kind: RayTransferKind, a: &[Expr]) -> Result<[Expr; 4]>;
    /// `BeamParameter(wavelen, z, z_r=None, w=None, n=1)`: its arguments.
    fn optics_beam_args(
        &self,
        wavelen: &Expr,
        z: &Expr,
        z_r: Option<&Expr>,
        w: Option<&Expr>,
        n: &Expr,
    ) -> Result<BeamArgs>;
    /// A property of a `BeamParameter` by name.
    fn optics_beam_property(&self, name: &str, b: &[Expr]) -> Result<Expr>;
    /// `RayTransferMatrix * BeamParameter`: the new beam's
    /// `(wavelen, z, z_r)` (its `n` is the default).
    fn optics_beam_transform(&self, abcd: &[Expr], beam: &[Expr]) -> Result<[Expr; 3]>;
    /// `waist2rayleigh(w, wavelen, n=1)`.
    fn optics_waist2rayleigh(&self, w: &Expr, wavelen: &Expr, n: &Expr) -> Result<Expr>;
    /// `rayleigh2waist(z_r, wavelen)`.
    fn optics_rayleigh2waist(&self, z_r: &Expr, wavelen: &Expr) -> Result<Expr>;
    /// `geometric_conj_ab(a, b)`.
    fn optics_geometric_conj_ab(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `geometric_conj_af(a, f)` (also `geometric_conj_bf`).
    fn optics_geometric_conj_af(&self, a: &Expr, f: &Expr) -> Result<Expr>;
    /// `gaussian_conj(s_in, z_r_in, f)`: `(s_out, z_r_out, m)`.
    fn optics_gaussian_conj(&self, s_in: &Expr, z_r_in: &Expr, f: &Expr) -> Result<[Expr; 3]>;
    /// `conjugate_gauss_beams(wavelen, waist_in, waist_out, f=f)`:
    /// `(s_in, s_out, f)`.
    fn optics_conjugate_gauss_beams(
        &self,
        wavelen: &Expr,
        waist_in: &Expr,
        waist_out: &Expr,
        f: &Expr,
    ) -> Result<[Expr; 3]>;
}

impl OpticsGaussoptContext for crate::Context {
    fn optics_ray_transfer(&self, kind: RayTransferKind, a: &[Expr]) -> Result<[Expr; 4]> {
        let (one, zero) = (self.one(), self.zero());
        Ok(match kind {
            RayTransferKind::FreeSpace => [one.clone(), a[0].clone(), zero, one],
            RayTransferKind::FlatRefraction => [one, zero.clone(), zero, self.div(&a[0], &a[1])?],
            RayTransferKind::CurvedRefraction => {
                let (r, n1, n2) = (&a[0], &a[1], &a[2]);
                let c = self.div(&self.div(&self.sub(n1, n2)?, r)?, n2)?;
                [one, zero.clone(), c, self.div(n1, n2)?]
            }
            RayTransferKind::FlatMirror => [one.clone(), zero.clone(), zero, one],
            RayTransferKind::CurvedMirror => {
                let c = self.div(&self.int(-2), &a[0])?;
                [one.clone(), zero, c, one]
            }
            RayTransferKind::ThinLens => {
                let c = self.div(&self.int(-1), &a[0])?;
                [one.clone(), zero, c, one]
            }
        })
    }
    fn optics_beam_args(
        &self,
        wavelen: &Expr,
        z: &Expr,
        z_r: Option<&Expr>,
        w: Option<&Expr>,
        n: &Expr,
    ) -> Result<BeamArgs> {
        // Given both, SymPy keeps `z_r` and ignores `w`.
        let z_r = match (z_r, w) {
            (Some(z_r), _) => z_r.clone(),
            (None, Some(w)) => self.optics_waist2rayleigh(w, wavelen, n)?,
            (None, None) => {
                return Err(Error::InvalidArgument(
                    "Must specify one of w and z_r.".into(),
                ));
            }
        };
        Ok([wavelen.clone(), z.clone(), z_r, n.clone()])
    }
    fn optics_beam_property(&self, name: &str, b: &[Expr]) -> Result<Expr> {
        let (wavelen, z, z_r, n) = (&b[0], &b[1], &b[2], &b[3]);
        let pi = self.special(Special::Pi);
        let w_0 = || -> Result<Expr> {
            let r = self.div(z_r, &self.mul([pi.clone(), n.clone()])?)?;
            self.sqrt(&self.mul([r, wavelen.clone()])?)
        };
        match name {
            "q" => self.add([z.clone(), self.mul([self.imaginary_unit(), z_r.clone()])?]),
            "radius" => {
                let r = self.pow(&self.div(z_r, z)?, &self.int(2))?;
                self.mul([z.clone(), self.add([self.one(), r])?])
            }
            "w" => {
                let r = self.pow(&self.div(z, z_r)?, &self.int(2))?;
                self.mul([w_0()?, self.sqrt(&self.add([self.one(), r])?)?])
            }
            "w_0" => w_0(),
            "divergence" => self.div(&self.div(wavelen, &pi)?, &w_0()?),
            "gouy" => self.func(Func::Atan2, &[z.clone(), z_r.clone()]),
            "waist_approximation_limit" => {
                self.div(&self.mul([self.int(2), wavelen.clone()])?, &pi)
            }
            _ => Err(Error::Attribute(format!(
                "'BeamParameter' object has no attribute '{name}'"
            ))),
        }
    }
    fn optics_beam_transform(&self, abcd: &[Expr], beam: &[Expr]) -> Result<[Expr; 3]> {
        let q = self.optics_beam_property("q", beam)?;
        let top = self.add([self.mul([abcd[0].clone(), q.clone()])?, abcd[1].clone()])?;
        let bottom = self.add([self.mul([abcd[2].clone(), q])?, abcd[3].clone()])?;
        let hints = Hints {
            complex: true,
            ..Hints::default()
        };
        let q = self.expand_hints(&self.div(&top, &bottom)?, &hints)?;
        let re = self.together(&self.func(Func::Re, std::slice::from_ref(&q))?)?;
        let im = self.together(&self.func(Func::Im, &[q])?)?;
        Ok([beam[0].clone(), re, im])
    }
    fn optics_waist2rayleigh(&self, w: &Expr, wavelen: &Expr, n: &Expr) -> Result<Expr> {
        let num = self.mul([
            self.pow(w, &self.int(2))?,
            n.clone(),
            self.special(Special::Pi),
        ])?;
        self.div(&num, wavelen)
    }
    fn optics_rayleigh2waist(&self, z_r: &Expr, wavelen: &Expr) -> Result<Expr> {
        self.sqrt(&self.mul([self.div(z_r, &self.special(Special::Pi))?, wavelen.clone()])?)
    }
    fn optics_geometric_conj_ab(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let a_inf = ask(a, Fact::Infinite) == Some(true);
        let b_inf = ask(b, Fact::Infinite) == Some(true);
        if a_inf || b_inf {
            return Ok(if b_inf { a.clone() } else { b.clone() });
        }
        self.div(
            &self.mul([a.clone(), b.clone()])?,
            &self.add([a.clone(), b.clone()])?,
        )
    }
    fn optics_geometric_conj_af(&self, a: &Expr, f: &Expr) -> Result<Expr> {
        self.neg(&self.optics_geometric_conj_ab(a, &self.neg(f)?)?)
    }
    fn optics_gaussian_conj(&self, s_in: &Expr, z_r_in: &Expr, f: &Expr) -> Result<[Expr; 3]> {
        let two = self.int(2);
        let one = self.one();
        let recip = |e: &Expr| self.div(&one, e);
        let shifted = self.add([
            s_in.clone(),
            self.div(&self.pow(z_r_in, &two)?, &self.sub(s_in, f)?)?,
        ])?;
        let s_out = recip(&self.add([self.neg(&recip(&shifted)?)?, recip(f)?])?)?;
        let denom = self.add([
            self.sub(&one, &self.pow(&self.div(s_in, f)?, &two)?)?,
            self.pow(&self.div(z_r_in, f)?, &two)?,
        ])?;
        let m = recip(&self.sqrt(&denom)?)?;
        let z_r_out = self.div(z_r_in, &denom)?;
        Ok([s_out, z_r_out, m])
    }
    fn optics_conjugate_gauss_beams(
        &self,
        wavelen: &Expr,
        waist_in: &Expr,
        waist_out: &Expr,
        f: &Expr,
    ) -> Result<[Expr; 3]> {
        let two = self.int(2);
        let m = self.div(waist_out, waist_in)?;
        let z = self.optics_waist2rayleigh(waist_in, wavelen, &self.one())?;
        let root = self.sqrt(&self.sub(
            &self.div(&self.one(), &self.pow(&m, &two)?)?,
            &self.div(&self.pow(&z, &two)?, &self.pow(f, &two)?)?,
        )?)?;
        let s_in = self.mul([f.clone(), self.sub(&self.one(), &root)?])?;
        let [s_out, _, _] = self.optics_gaussian_conj(&s_in, &z, f)?;
        Ok([s_in, s_out, f.clone()])
    }
}
