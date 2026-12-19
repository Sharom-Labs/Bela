//! `gain_margin(system)` and `phase_margin(system)`: the crossover found by
//! `solveset` over `Interval.Lopen(0, oo)` in a real `Dummy('w')`.
//! SymPy Development Team, BSD-3-Clause; physics/control/control_plots.py.
use crate::assume::Fact;
use crate::expr::Special;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;
use crate::{Compound, Error, Expr, Func, Node, Result};
#[allow(unused_imports)]
use bela_solvers::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlMarginsContext {
    /// `gain_margin(system)` (`phase` false) or `phase_margin(system)`.
    fn control_margin(&self, system: &Expr, phase: bool) -> Result<Expr>;
}

impl ControlMarginsContext for crate::Context {
    fn control_margin(&self, system: &Expr, phase: bool) -> Result<Expr> {
        if !matches!(
            system.node(),
            Node::Compound(
                crate::control::head::TRANSFER_FUNCTION
                    | crate::control::head::PID_CONTROLLER
                    | crate::control::head::SERIES
                    | crate::control::head::PARALLEL
                    | crate::control::head::FEEDBACK,
                _
            )
        ) {
            return Err(Error::InvalidArgument(
                "Margins are only applicable for SISO LTI systems.".into(),
            ));
        }
        let w = self.dummy(Some("w"), &[(Fact::Real, true)], None)?;
        let repl = self.py_mul(&self.special(Special::ImaginaryUnit), &w)?;
        let expr = self.control_to_expr(system)?;
        let extra = self.free_symbols(&expr).len() > 1;
        if post_order(std::slice::from_ref(&expr))
            .iter()
            .any(|e| crate::build::exp::exp_arg(e).is_some())
        {
            return Err(Error::NotImplemented(
                "Margins for systems with Time delay terms are not supported.".into(),
            ));
        }
        if extra {
            return Err(Error::InvalidArgument(
                "Extra degree of freedom found. Make sure that there are no free symbols in \
                 the dynamical system other than the variable of Laplace transform."
                    .into(),
            ));
        }
        let we = self.subs(&expr, self.control_var(system)?, &repl)?;
        let abs = self.func(Func::Abs, std::slice::from_ref(&we))?;
        let mag = self.py_mul(&self.int(20), &self.log_base(&abs, &self.int(10))?)?;
        let domain = self.interval(&self.zero(), &self.special(Special::Infinity), true, false)?;
        let target = if phase {
            mag.clone()
        } else {
            let (_, im) = self.as_real_imag_pub(&we)?;
            let im = self.cancel(&im, &[])?;
            self.fraction(&im, false).0
        };
        let solutions = self.solveset(&target, &w, &domain)?;
        let solutions = self.set_elements(&solutions).map_err(|_| {
            Error::Type(format!(
                "'{}' object is not iterable",
                crate::order::class_name(&solutions)
            ))
        })?;
        if !phase {
            return match solutions.first() {
                None => Ok(self.special(Special::Infinity)),
                Some(s) => self.py_neg(&self.subs(&mag, &w, s)?),
            };
        }
        let c180 = self.int(180);
        let mut pm = match solutions.first() {
            None => self.int(-180),
            Some(s) => {
                let a = self.func(Func::Arg, std::slice::from_ref(&we))?;
                let deg = self.py_div(&self.py_mul(&a, &c180)?, &self.special(Special::Pi))?;
                let v = self.py_add(&self.subs(&deg, &w, s)?, &c180)?;
                self.func(Func::Mod, &[v, self.int(360)])?
            }
        };
        let ge = self.relational(Compound::GreaterThan, &pm, &c180)?;
        let ge = match ge.node() {
            Node::Special(Special::True) => true,
            Node::Special(Special::False) => false,
            _ => return Err(Error::RelationalTruth(ge)),
        };
        if ge {
            pm = self.py_sub(&pm, &self.int(360))?;
        }
        Ok(pm)
    }
}
