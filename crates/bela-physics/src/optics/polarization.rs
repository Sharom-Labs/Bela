//! Polarization optics (`polarization.py`): Jones and Stokes vectors and
//! the Jones and Mueller matrices of optical elements. Every function
//! returns an explicit matrix node.
use crate::build::simplify_settings::SimplifyOpts;
use crate::expr::{Func, Special};
use crate::matrix_data::Matrix;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_core::matrix_node as immutable;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OpticsPolarizationContext {
    /// `jones_vector(psi, chi)`.
    fn optics_jones_vector(&self, psi: &Expr, chi: &Expr) -> Result<Expr>;
    /// `stokes_vector(psi, chi, p=1, I=1)`.
    fn optics_stokes_vector(
        &self,
        psi: &Expr,
        chi: &Expr,
        p: &Expr,
        intensity: &Expr,
    ) -> Result<Expr>;
    /// `jones_2_stokes(e)` for the two components of a Jones vector.
    fn optics_jones_2_stokes(&self, e: &[Expr]) -> Result<Expr>;
    /// `linear_polarizer(theta=0)`.
    fn optics_linear_polarizer(&self, theta: &Expr) -> Result<Expr>;
    /// `phase_retarder(theta=0, delta=0)`.
    fn optics_phase_retarder(&self, theta: &Expr, delta: &Expr) -> Result<Expr>;
    /// `half_wave_retarder(theta)`.
    fn optics_half_wave_retarder(&self, theta: &Expr) -> Result<Expr>;
    /// `quarter_wave_retarder(theta)`.
    fn optics_quarter_wave_retarder(&self, theta: &Expr) -> Result<Expr>;
    /// `transmissive_filter(T)`.
    fn optics_transmissive_filter(&self, t: &Expr) -> Result<Expr>;
    /// `reflective_filter(R)`.
    fn optics_reflective_filter(&self, r: &Expr) -> Result<Expr>;
    /// `mueller_matrix(J)`: `simplify(A*TensorProduct(J, conj(J))*A.inv())`.
    fn optics_mueller_matrix(&self, j: &Matrix) -> Result<Expr>;
    /// `polarizing_beam_splitter(Tp=1, Rs=1, Ts=0, Rp=0, phia=0, phib=0)`.
    fn optics_polarizing_beam_splitter(&self, a: &[Expr]) -> Result<Expr>;
}

impl OpticsPolarizationContext for crate::Context {
    fn optics_jones_vector(&self, psi: &Expr, chi: &Expr) -> Result<Expr> {
        let (sc, cc) = (self.pol_f(Func::Sin, chi)?, self.pol_f(Func::Cos, chi)?);
        let (sp, cp) = (self.pol_f(Func::Sin, psi)?, self.pol_f(Func::Cos, psi)?);
        let i = self.imaginary_unit();
        let top = self.add([
            self.mul([self.neg(&i)?, sc.clone(), sp.clone()])?,
            self.mul([cc.clone(), cp.clone()])?,
        ])?;
        let bottom = self.add([self.mul([i, sc, cp])?, self.mul([sp, cc])?])?;
        self.pol_matrix(2, 1, vec![top, bottom])
    }
    fn optics_stokes_vector(
        &self,
        psi: &Expr,
        chi: &Expr,
        p: &Expr,
        intensity: &Expr,
    ) -> Result<Expr> {
        let two = |e: &Expr| self.mul([self.int(2), e.clone()]);
        let ip = self.mul([intensity.clone(), p.clone()])?;
        let c2chi = self.pol_f(Func::Cos, &two(chi)?)?;
        let s1 = self.mul([
            ip.clone(),
            self.pol_f(Func::Cos, &two(psi)?)?,
            c2chi.clone(),
        ])?;
        let s2 = self.mul([ip.clone(), self.pol_f(Func::Sin, &two(psi)?)?, c2chi])?;
        let s3 = self.mul([ip, self.pol_f(Func::Sin, &two(chi)?)?])?;
        self.pol_matrix(4, 1, vec![intensity.clone(), s1, s2, s3])
    }
    fn optics_jones_2_stokes(&self, e: &[Expr]) -> Result<Expr> {
        let [ex, ey] = e else {
            return Err(Error::InvalidArgument(format!(
                "too many values to unpack (expected 2, got {})",
                e.len()
            )));
        };
        let two = self.int(2);
        let abs2 = |v: &Expr| self.pow(&self.pol_f(Func::Abs, v)?, &two);
        let cross = self.mul([ex.clone(), self.pol_f(Func::Conjugate, ey)?])?;
        self.pol_matrix(
            4,
            1,
            vec![
                self.add([abs2(ex)?, abs2(ey)?])?,
                self.sub(&abs2(ex)?, &abs2(ey)?)?,
                self.mul([two.clone(), self.pol_f(Func::Re, &cross)?])?,
                self.mul([self.int(-2), self.pol_f(Func::Im, &cross)?])?,
            ],
        )
    }
    fn optics_linear_polarizer(&self, theta: &Expr) -> Result<Expr> {
        let (s, c) = (self.pol_f(Func::Sin, theta)?, self.pol_f(Func::Cos, theta)?);
        let two = self.int(2);
        let sc = self.mul([s.clone(), c.clone()])?;
        self.pol_matrix(
            2,
            2,
            vec![self.pow(&c, &two)?, sc.clone(), sc, self.pow(&s, &two)?],
        )
    }
    fn optics_phase_retarder(&self, theta: &Expr, delta: &Expr) -> Result<Expr> {
        let (s, c) = (self.pol_f(Func::Sin, theta)?, self.pol_f(Func::Cos, theta)?);
        let two = self.int(2);
        let i = self.imaginary_unit();
        let e = self.pol_f(Func::Exp, &self.mul([i.clone(), delta.clone()])?)?;
        let (s2, c2) = (self.pow(&s, &two)?, self.pow(&c, &two)?);
        // `(1-exp(I*delta))*cos(theta)*sin(theta)`, left to right: the
        // first product distributes a rational cosine over the sum.
        let off = self.mul([
            self.mul([self.sub(&self.one(), &e)?, c.clone()])?,
            s.clone(),
        ])?;
        let r = Matrix::new(
            2,
            2,
            vec![
                self.add([c2.clone(), self.mul([e.clone(), s2.clone()])?])?,
                off.clone(),
                off,
                self.add([s2, self.mul([e, c2])?])?,
            ],
        );
        let half = self.div(&self.mul([self.neg(&i)?, delta.clone()])?, &two)?;
        let scale = self.pol_f(Func::Exp, &half)?;
        Ok(immutable::from_matrix(
            self,
            &self.matrix_scalar_mul(&r, &scale, false),
        ))
    }
    fn optics_half_wave_retarder(&self, theta: &Expr) -> Result<Expr> {
        self.optics_phase_retarder(theta, &self.special(Special::Pi))
    }
    fn optics_quarter_wave_retarder(&self, theta: &Expr) -> Result<Expr> {
        self.optics_phase_retarder(theta, &self.div(&self.special(Special::Pi), &self.int(2))?)
    }
    fn optics_transmissive_filter(&self, t: &Expr) -> Result<Expr> {
        let r = self.sqrt(t)?;
        self.pol_matrix(2, 2, vec![r.clone(), self.zero(), self.zero(), r])
    }
    fn optics_reflective_filter(&self, r: &Expr) -> Result<Expr> {
        let s = self.sqrt(r)?;
        self.pol_matrix(
            2,
            2,
            vec![s.clone(), self.zero(), self.zero(), self.neg(&s)?],
        )
    }
    fn optics_mueller_matrix(&self, j: &Matrix) -> Result<Expr> {
        let i = self.imaginary_unit();
        let (o, z, m) = (self.one(), self.zero(), self.int(-1));
        let a = Matrix::new(
            4,
            4,
            vec![
                o.clone(),
                z.clone(),
                z.clone(),
                o.clone(),
                o.clone(),
                z.clone(),
                z.clone(),
                m,
                z.clone(),
                o.clone(),
                o,
                z.clone(),
                z.clone(),
                self.neg(&i)?,
                i,
                z,
            ],
        );
        let conj = Matrix::new(
            j.rows,
            j.cols,
            j.data
                .iter()
                .map(|e| self.pol_f(Func::Conjugate, e))
                .collect::<Result<_>>()?,
        );
        let tp = self.optics_kronecker(j, &conj)?;
        let inv = self.matrix_inv(&a)?;
        let prod = self.matrix_mul(&self.matrix_mul(&a, &tp), &inv);
        let data = prod
            .data
            .iter()
            .map(|e| self.simplify(e, SimplifyOpts::default()))
            .collect::<Result<_>>()?;
        self.pol_matrix(prod.rows, prod.cols, data)
    }
    fn optics_polarizing_beam_splitter(&self, a: &[Expr]) -> Result<Expr> {
        let (tp, rs, ts, rp, phia, phib) = (&a[0], &a[1], &a[2], &a[3], &a[4], &a[5]);
        let i = self.imaginary_unit();
        let z = self.zero();
        let phase = |phi: &Expr| self.pol_f(Func::Exp, &self.mul([i.clone(), phi.clone()])?);
        let reflect =
            |phi: &Expr| -> Result<Expr> { self.mul([self.neg(&i)?, self.sqrt(rs)?, phase(phi)?]) };
        let irp = self.mul([i.clone(), self.sqrt(rp)?])?;
        let (stp, sts) = (self.sqrt(tp)?, self.sqrt(ts)?);
        self.pol_matrix(
            4,
            4,
            vec![
                stp.clone(),
                z.clone(),
                irp.clone(),
                z.clone(),
                z.clone(),
                sts.clone(),
                z.clone(),
                reflect(phia)?,
                irp,
                z.clone(),
                stp,
                z.clone(),
                z.clone(),
                reflect(phib)?,
                z,
                sts,
            ],
        )
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait OpticsPolarizationContextInternal {
    fn pol_f(&self, f: Func, e: &Expr) -> Result<Expr>;
    fn pol_matrix(&self, rows: usize, cols: usize, data: Vec<Expr>) -> Result<Expr>;
    /// The Kronecker product of two matrices (quantum's `TensorProduct`).
    fn optics_kronecker(&self, a: &Matrix, b: &Matrix) -> Result<Matrix>;
}

impl OpticsPolarizationContextInternal for crate::Context {
    fn pol_f(&self, f: Func, e: &Expr) -> Result<Expr> {
        self.func(f, std::slice::from_ref(e))
    }
    fn pol_matrix(&self, rows: usize, cols: usize, data: Vec<Expr>) -> Result<Expr> {
        immutable::new(self, rows, cols, data)
    }
    fn optics_kronecker(&self, a: &Matrix, b: &Matrix) -> Result<Matrix> {
        let (rows, cols) = (a.rows * b.rows, a.cols * b.cols);
        let mut data = Vec::with_capacity(rows * cols);
        for i in 0..rows {
            for k in 0..cols {
                let x = a.get(i / b.rows, k / b.cols);
                let y = b.get(i % b.rows, k % b.cols);
                data.push(self.mul([x.clone(), y.clone()])?);
            }
        }
        Ok(Matrix::new(rows, cols, data))
    }
}
