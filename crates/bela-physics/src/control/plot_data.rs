//! The data of SymPy's `control_plots`: the checks on the system, the
//! poles and zeros, and the expressions the step, impulse and ramp
//! responses, Bode, Nyquist and Nichols plots sample (the sampling is the
//! host's plotting series), with Bode's phase unwrapping.
//! SymPy Development Team, BSD-3-Clause; physics/control/control_plots.py.
use crate::assume::{Fact, ask};
use crate::expr::Special;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;
use crate::{Compound, Context, Error, Expr, Func, Node, Result};
#[allow(unused_imports)]
use bela_integrals::prelude::*;
use bela_polys::domain::Dom;
use bela_polytools::prelude::PartfracContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::RootsNumericalContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// The input whose response `control_response_expr` gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    Step,
    Impulse,
    Ramp,
}

/// `isinstance(system, SISOLinearTimeInvariant)`.
fn is_siso(system: &Expr) -> bool {
    matches!(
        system.node(),
        Node::Compound(
            crate::control::head::TRANSFER_FUNCTION
                | crate::control::head::PID_CONTROLLER
                | crate::control::head::SERIES
                | crate::control::head::PARALLEL
                | crate::control::head::FEEDBACK,
            _
        )
    )
}

/// `bool(a < 0)`, with SymPy's `TypeError` for an undecided relational.
fn negative(c: &Context, a: &Expr) -> Result<bool> {
    let r = c.relational(Compound::StrictLessThan, a, &c.int(0))?;
    match r.node() {
        Node::Special(Special::True) => Ok(true),
        Node::Special(Special::False) => Ok(false),
        _ => Err(Error::Type(format!(
            "cannot determine truth value of Relational: {}",
            crate::display::to_str(&r)
        ))),
    }
}

/// `y - k*2*pi` correctly rounded, as SymPy's `y[i] - 2*pi` assigned back
/// to a float array.
fn shift_turns(y: f64, k: i64) -> f64 {
    use bela_mp::Rnd;
    use bela_mp::mpf::{from_float, from_int, mpf_add, mpf_mul, to_float};
    let pi = bela_mp::elefun::mpf_pi(200, Rnd::Nearest);
    let turns = mpf_mul(&from_int(2 * k, 64, Rnd::Nearest), &pi, 200, Rnd::Nearest);
    let r = mpf_add(&from_float(y, 53, Rnd::Nearest), &turns, 53, Rnd::Nearest);
    to_float(&r, Rnd::Nearest)
}

/// Bode's phase unwrapping: each step of more than half a turn (`pi`
/// radians, or 180 degrees) is brought back by a whole turn.
pub fn control_unwrap_phase(y: &mut [f64], degrees: bool) {
    let half = if degrees { 180.0 } else { std::f64::consts::PI };
    for i in 1..y.len() {
        let d = y[i] - y[i - 1];
        let k = if d > half {
            -1
        } else if d < -half {
            1
        } else {
            continue;
        };
        y[i] = if degrees {
            y[i] + k as f64 * 360.0
        } else {
            shift_turns(y[i], k)
        };
    }
}

fn evalf_error(e: crate::EvalfError) -> Error {
    use crate::EvalfError as E;
    match e {
        E::PrecisionExhausted(m) | E::NotImplemented(m) | E::Unsupported(m) => {
            Error::Unsupported(m)
        }
        E::Value(m) => Error::InvalidArgument(m),
        E::Type(m) => Error::Type(m),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlPlotDataContext {
    /// SymPy's `_check_system(system)`: a SISO system with no free symbol
    /// but its variable and no time delay.
    fn control_plot_check(&self, system: &Expr) -> Result<()>;
    /// `pole_zero_numerical_data(system)`'s roots: the zeros and the poles,
    /// each with whether it is real (a float rather than a complex).
    #[allow(clippy::type_complexity)]
    fn control_pole_zero(&self, system: &Expr) -> Result<(Vec<(Expr, bool)>, Vec<(Expr, bool)>)>;
    /// The response of `system` to a unit step, a unit impulse or a ramp of
    /// `slope`, in time `t`, evaluated to `prec` digits:
    /// `_fast_inverse_laplace(apart(input*system, s, full=True), s, t)`.
    /// The checks come first, in SymPy's order.
    fn control_response_expr(
        &self,
        system: &Expr,
        kind: Response,
        slope: &Expr,
        lower_limit: &Expr,
        prec: i64,
        t: &Expr,
    ) -> Result<Expr>;
    /// The magnitude (dB) or phase of `system` at frequency `w`, as
    /// `bode_{magnitude,phase}_numerical_data` samples it; `freq_unit` is
    /// "rad/sec" or "Hz", `phase_unit` "rad" or "deg".
    fn control_bode_expr(
        &self,
        system: &Expr,
        phase: bool,
        freq_unit: &str,
        phase_unit: &str,
        w: &Expr,
    ) -> Result<Expr>;
    /// `nyquist_plot_expr(system)`'s real and imaginary parts, or
    /// `nichols_plot_expr(system)`'s magnitude (dB) and phase (degrees), of
    /// `system` at frequency `w`.
    fn control_plot_expr(&self, system: &Expr, nichols: bool, w: &Expr) -> Result<(Expr, Expr)>;
}

impl ControlPlotDataContext for crate::Context {
    fn control_plot_check(&self, system: &Expr) -> Result<()> {
        if !is_siso(system) {
            return Err(Error::NotImplemented(
                "Only SISO LTI systems are currently supported.".into(),
            ));
        }
        let expr = self.control_to_expr(system)?;
        if self.free_symbols(&expr).len() > 1 {
            return Err(Error::InvalidArgument(
                "Extra degree of freedom found. Make sure that there are no free symbols in \
                 the dynamical system other than the variable of Laplace transform."
                    .into(),
            ));
        }
        let has_exp = post_order(std::slice::from_ref(&expr))
            .iter()
            .any(|e| crate::build::exp::exp_arg(e).is_some());
        if has_exp {
            return Err(Error::NotImplemented(
                "Time delay terms are not supported.".into(),
            ));
        }
        Ok(())
    }
    #[allow(clippy::type_complexity)]
    fn control_pole_zero(&self, system: &Expr) -> Result<(Vec<(Expr, bool)>, Vec<(Expr, bool)>)> {
        self.control_plot_check(system)?;
        let tf = self.control_doit(system)?;
        let Node::Compound(crate::control::head::TRANSFER_FUNCTION, a) = tf.node() else {
            return Err(Error::Type("expected a TransferFunction".into()));
        };
        let roots = |e: &Expr| -> Result<Vec<(Expr, bool)>> {
            let p = self.poly_new(e, std::slice::from_ref(&a[2]), None)?;
            let rs = if matches!(p.dom, Dom::ZZ | Dom::QQ) {
                self.rootof_all_roots(&p, true)?
            } else {
                self.poly_nroots(&p, 15, 50, true)?
            };
            Ok(rs
                .into_iter()
                .map(|r| {
                    let real = ask(&r, Fact::Real) == Some(true);
                    (r, real)
                })
                .collect())
        };
        Ok((roots(&a[0])?, roots(&a[1])?))
    }
    fn control_response_expr(
        &self,
        system: &Expr,
        kind: Response,
        slope: &Expr,
        lower_limit: &Expr,
        prec: i64,
        t: &Expr,
    ) -> Result<Expr> {
        if kind == Response::Ramp && negative(self, slope)? {
            return Err(Error::InvalidArgument(
                "Slope must be greater than or equal to zero.".into(),
            ));
        }
        if negative(self, lower_limit)? {
            return Err(Error::InvalidArgument(
                "Lower limit of time must be greater than or equal to zero.".into(),
            ));
        }
        self.control_plot_check(system)?;
        let s = self.control_var(system)?.clone();
        let expr = self.control_to_expr(system)?;
        let expr = match kind {
            Response::Step => self.div(&expr, &s)?,
            Response::Impulse => expr,
            Response::Ramp => {
                let sq = self.pow(&s, &self.int(2))?;
                self.div(&self.mul([slope.clone(), expr])?, &sq)?
            }
        };
        let expr = self.apart(&expr, Some(&s), true)?;
        let y = self.fast_inverse_laplace(&expr, &s, t)?;
        self.evalf(&y, prec, &crate::build::evalf::EvalfOptions::default())
            .map_err(evalf_error)
    }
    fn control_bode_expr(
        &self,
        system: &Expr,
        phase: bool,
        freq_unit: &str,
        phase_unit: &str,
        w: &Expr,
    ) -> Result<Expr> {
        self.control_plot_check(system)?;
        if !matches!(freq_unit, "rad/sec" | "Hz") {
            return Err(Error::InvalidArgument(
                "Only \"rad/sec\" and \"Hz\" are accepted frequency units.".into(),
            ));
        }
        if phase && !matches!(phase_unit, "rad" | "deg") {
            return Err(Error::InvalidArgument(
                "Only \"rad\" and \"deg\" are accepted phase units.".into(),
            ));
        }
        let we = self.control_at_frequency(system, w, freq_unit == "Hz")?;
        if !phase {
            return self.decibels(&we);
        }
        let arg = self.func(Func::Arg, &[we])?;
        if phase_unit == "deg" {
            self.degrees(&arg)
        } else {
            Ok(arg)
        }
    }
    fn control_plot_expr(&self, system: &Expr, nichols: bool, w: &Expr) -> Result<(Expr, Expr)> {
        let we = self.control_at_frequency(system, w, false)?;
        if !nichols {
            return self.as_real_imag_pub(&we);
        }
        let db = self.decibels(&we)?;
        let phase = self.func(Func::Arg, &[we])?;
        Ok((db, self.degrees(&phase)?))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlPlotDataContextInternal {
    /// `system` at `s = I*w` (`2*pi*I*w` in hertz).
    fn control_at_frequency(&self, system: &Expr, w: &Expr, hz: bool) -> Result<Expr>;
    /// `20*log(Abs(e), 10)`.
    fn decibels(&self, e: &Expr) -> Result<Expr>;
    /// `deg(r)`: `r*180/pi`.
    fn degrees(&self, r: &Expr) -> Result<Expr>;
}

impl ControlPlotDataContextInternal for crate::Context {
    fn control_at_frequency(&self, system: &Expr, w: &Expr, hz: bool) -> Result<Expr> {
        let iw = self.mul([self.imaginary_unit(), w.clone()])?;
        let repl = if hz {
            self.mul([self.int(2), self.special(Special::Pi), iw])?
        } else {
            iw
        };
        let expr = self.control_to_expr(system)?;
        self.subs(&expr, self.control_var(system)?, &repl)
    }
    fn decibels(&self, e: &Expr) -> Result<Expr> {
        let mag = self.func(Func::Abs, std::slice::from_ref(e))?;
        self.mul([self.int(20), self.log_base(&mag, &self.int(10))?])
    }
    fn degrees(&self, r: &Expr) -> Result<Expr> {
        let r = self.mul([r.clone(), self.int(180)])?;
        self.div(&r, &self.special(Special::Pi))
    }
}
