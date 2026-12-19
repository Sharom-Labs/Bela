//! One step of the L-stable Rosenbrock 2(3) pair of Shampine and Reichelt
//! (MATLAB's `ode23s`): second order, third-order error estimate, FSAL.
use std::f64::consts::SQRT_2;

use bela_core::Result;

use crate::linalg;
use crate::system::Rhs;

pub(crate) const D: f64 = 1.0 / (2.0 + SQRT_2);
const E32: f64 = 6.0 + SQRT_2;

pub(crate) struct Rosenbrock {
    n: usize,
    jac: Vec<f64>,
    ft: Vec<f64>,
    w: Vec<f64>,
    pivots: Vec<usize>,
    pub k1: Vec<f64>,
    pub k2: Vec<f64>,
    k3: Vec<f64>,
    f1: Vec<f64>,
    /// `f(t + h, y1)`, the next step's first derivative.
    pub f2: Vec<f64>,
    stage: Vec<f64>,
    pub y1: Vec<f64>,
    pub error: Vec<f64>,
}

impl Rosenbrock {
    pub fn new(n: usize) -> Self {
        let v = || vec![0.0; n];
        Self {
            n,
            jac: vec![0.0; n * n],
            ft: v(),
            w: vec![0.0; n * n],
            pivots: vec![0; n],
            k1: v(),
            k2: v(),
            k3: v(),
            f1: v(),
            f2: v(),
            stage: v(),
            y1: v(),
            error: v(),
        }
    }

    /// Evaluate the Jacobian at the step start; rejected attempts reuse it.
    pub fn prepare(&mut self, f: &dyn Rhs, t: f64, y: &[f64], f0: &[f64]) -> Result<()> {
        f.jacobian(t, y, f0, &mut self.jac, &mut self.ft)
    }

    /// Attempt a step of size `h` from `(t, y)` with `f0 = f(t, y)`.
    /// False when the iteration matrix is singular (the caller shrinks `h`).
    pub fn step(&mut self, f: &dyn Rhs, t: f64, y: &[f64], f0: &[f64], h: f64) -> Result<bool> {
        let n = self.n;
        let hd = h * D;
        for i in 0..n {
            for j in 0..n {
                self.w[i * n + j] = f64::from(u8::from(i == j)) - hd * self.jac[i * n + j];
            }
        }
        if linalg::factor(&mut self.w, n, &mut self.pivots).is_none() {
            return Ok(false);
        }
        for i in 0..n {
            self.k1[i] = f0[i] + hd * self.ft[i];
        }
        linalg::solve(&self.w, n, &self.pivots, &mut self.k1);
        for i in 0..n {
            self.stage[i] = y[i] + 0.5 * h * self.k1[i];
        }
        f.eval(t + 0.5 * h, &self.stage, &mut self.f1)?;
        for i in 0..n {
            self.k2[i] = self.f1[i] - self.k1[i];
        }
        linalg::solve(&self.w, n, &self.pivots, &mut self.k2);
        for i in 0..n {
            self.k2[i] += self.k1[i];
            self.y1[i] = y[i] + h * self.k2[i];
        }
        f.eval(t + h, &self.y1, &mut self.f2)?;
        for i in 0..n {
            self.k3[i] = self.f2[i]
                - E32 * (self.k2[i] - self.f1[i])
                - 2.0 * (self.k1[i] - f0[i])
                + hd * self.ft[i];
        }
        linalg::solve(&self.w, n, &self.pivots, &mut self.k3);
        for i in 0..n {
            self.error[i] = h / 6.0 * (self.k1[i] - 2.0 * self.k2[i] + self.k3[i]);
        }
        Ok(true)
    }

    /// Dense-output coefficients of the last step: `y0`, `h k1`, `h k2`.
    pub fn dense(&self, y: &[f64], h: f64) -> Box<[f64]> {
        let mut out = Vec::with_capacity(3 * self.n);
        out.extend_from_slice(y);
        out.extend(self.k1.iter().map(|k| h * k));
        out.extend(self.k2.iter().map(|k| h * k));
        out.into_boxed_slice()
    }
}
