//! The first-order system `y' = f(t, y)` seen by the integrators.
use bela_core::{Error, Result};

/// A right-hand side `f(t, y)`.
pub trait Rhs {
    /// The number of state components.
    fn dim(&self) -> usize;

    /// Write `f(t, y)` into `dy`.
    fn eval(&self, t: f64, y: &[f64], dy: &mut [f64]) -> Result<()>;

    /// A bound on the total degree of `f` when it is known to be a polynomial
    /// in `(t, y)`.
    fn degree(&self) -> Option<u32> {
        None
    }

    /// Centers and widths of features visible in a symbolic right-hand side.
    #[doc(hidden)]
    fn quadratic_peaks(&self) -> &[(f64, f64)] {
        &[]
    }

    /// Write `f` at many independent points, a column per component: at point
    /// `p`, component `i` of the state is `y[i * t.len() + p]` and that of the
    /// result `dy[i * t.len() + p]`. The default evaluates point by point.
    fn eval_many(&self, t: &[f64], y: &[f64], dy: &mut [f64]) -> Result<()> {
        let points = t.len();
        let mut state = vec![0.0; self.dim()];
        let mut out = vec![0.0; self.dim()];
        for (p, &t) in t.iter().enumerate() {
            for (i, v) in state.iter_mut().enumerate() {
                *v = y[i * points + p];
            }
            self.eval(t, &state, &mut out)?;
            for (i, v) in out.iter().enumerate() {
                dy[i * points + p] = *v;
            }
        }
        Ok(())
    }

    /// Write the Jacobian `∂f/∂y` (row-major) into `jac` and `∂f/∂t` into
    /// `ft`, given `f0 = f(t, y)`. The default uses forward differences.
    fn jacobian(
        &self,
        t: f64,
        y: &[f64],
        f0: &[f64],
        jac: &mut [f64],
        ft: &mut [f64],
    ) -> Result<()> {
        let n = self.dim();
        let mut shifted = y.to_vec();
        let mut f1 = vec![0.0; n];
        let root = f64::EPSILON.sqrt();
        for j in 0..n {
            let delta = root * y[j].abs().max(1e-6);
            shifted[j] = y[j] + delta;
            let delta = shifted[j] - y[j];
            self.eval(t, &shifted, &mut f1)?;
            for i in 0..n {
                jac[i * n + j] = (f1[i] - f0[i]) / delta;
            }
            shifted[j] = y[j];
        }
        let delta = root * t.abs().max(1e-6);
        let delta = (t + delta) - t;
        self.eval(t + delta, y, &mut f1)?;
        for i in 0..n {
            ft[i] = (f1[i] - f0[i]) / delta;
        }
        Ok(())
    }
}

/// `s ↦ -f(-s, y)`: integrating backwards in `t` as forwards in `s = -t`.
pub(crate) struct Reversed<'a>(pub &'a dyn Rhs);

impl Rhs for Reversed<'_> {
    fn dim(&self) -> usize {
        self.0.dim()
    }

    fn eval(&self, s: f64, y: &[f64], dy: &mut [f64]) -> Result<()> {
        self.0.eval(-s, y, dy)?;
        dy.iter_mut().for_each(|v| *v = -*v);
        Ok(())
    }

    fn degree(&self) -> Option<u32> {
        self.0.degree()
    }

    fn eval_many(&self, s: &[f64], y: &[f64], dy: &mut [f64]) -> Result<()> {
        let t: Vec<f64> = s.iter().map(|s| -s).collect();
        self.0.eval_many(&t, y, dy)?;
        dy.iter_mut().for_each(|v| *v = -*v);
        Ok(())
    }

    fn jacobian(
        &self,
        s: f64,
        y: &[f64],
        f0: &[f64],
        jac: &mut [f64],
        ft: &mut [f64],
    ) -> Result<()> {
        let negated: Vec<f64> = f0.iter().map(|v| -v).collect();
        self.0.jacobian(-s, y, &negated, jac, ft)?;
        // d/dy of -f is -J; d/ds of -f(-s, y) is +f_t.
        jac.iter_mut().for_each(|v| *v = -*v);
        Ok(())
    }
}

pub(crate) fn not_finite(t: f64) -> Error {
    Error::InvalidArgument(format!(
        "the right-hand side is not finite at t = {t} (a singularity or a value outside its domain)"
    ))
}
