//! `Wavefunction` (`state.py`): a function of coordinates with bounds,
//! for representations in continuous bases. Its arguments are the
//! functional form and the coordinates, each a symbol or a
//! `(symbol, lower, upper)` tuple.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{QArg, QRole, is};
use crate::error::Error;
use crate::expr::{Compound, Node};
use crate::{Expr, Result, Special};

fn is_tuple(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::Tuple, _))
}

/// `Wavefunction.variables`.
pub(crate) fn variables(e: &Expr) -> Vec<Expr> {
    e.args()[1..]
        .iter()
        .map(|g| {
            if is_tuple(g) {
                g.args()[0].clone()
            } else {
                g.clone()
            }
        })
        .collect()
}

/// `Wavefunction.expr`.
fn expr(e: &Expr) -> &Expr {
    &e.args()[0]
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumWavefunctionContext {
    /// `Wavefunction.__call__(*args, **options)`: the value at a point (0
    /// outside the bounds). Each argument comes with whether it was a
    /// SymPy `Expr` (a plain Python number is always compared with the
    /// bounds); an option names a free symbol to substitute.
    fn wavefunction_call(
        &self,
        e: &Expr,
        args: &[(Expr, bool)],
        options: &[(String, Expr)],
    ) -> Result<Expr>;
    /// `Wavefunction.norm`: the square root of `|psi|**2` integrated over
    /// the coordinates within their bounds.
    fn wavefunction_norm(&self, e: &Expr) -> Result<Expr>;
    /// `Wavefunction.is_normalized`: `equal_valued(self.norm, 1)`.
    fn wavefunction_is_normalized(&self, e: &Expr) -> Result<bool>;
    /// `Wavefunction.normalize()`.
    fn wavefunction_normalize(&self, e: &Expr) -> Result<Expr>;
    /// `Wavefunction.prob()`: `|psi|**2` over the variables (without
    /// their bounds).
    fn wavefunction_prob(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumWavefunctionContext for crate::Context {
    fn wavefunction_call(
        &self,
        e: &Expr,
        args: &[(Expr, bool)],
        options: &[(String, Expr)],
    ) -> Result<Expr> {
        let var = variables(e);
        if args.len() != var.len() {
            return Err(Error::NotImplemented(
                "Incorrect number of arguments to function!".into(),
            ));
        }
        let is_true = |r: Result<Expr>| -> Result<bool> {
            Ok(matches!(r?.node(), Node::Special(Special::True)))
        };
        // (SymPy's loop doesn't advance to the next argument after
        // skipping one.)
        let mut ct = 0;
        for v in &var {
            let (lower, upper) = self.wavefunction_limit(e, v);
            let (a, is_expr) = &args[ct];
            if *is_expr {
                let fs = self.free_symbols(a);
                if !(fs.contains(&lower) || fs.contains(&upper)) {
                    continue;
                }
            }
            if is_true(self.relational(Compound::StrictLessThan, a, &lower))?
                || is_true(self.relational(Compound::StrictGreaterThan, a, &upper))?
            {
                return Ok(self.zero());
            }
            ct += 1;
        }
        let mut ex = expr(e).clone();
        for symbol in self.free_symbols(&ex).into_iter().collect::<Vec<_>>() {
            let name = crate::display::to_str(&symbol);
            if let Some((_, val)) = options.iter().find(|(k, _)| *k == name) {
                ex = self.subs(&ex, &symbol, val)?;
            }
        }
        for (v, (a, _)) in var.iter().zip(args) {
            if v != a {
                ex = self.subs(&ex, v, a)?;
            }
        }
        Ok(ex)
    }
    fn wavefunction_norm(&self, e: &Expr) -> Result<Expr> {
        let ex = expr(e);
        let mut exp = self.mul_(vec![ex.clone(), self.conjugate_(ex)]);
        for v in variables(e) {
            let (lo, hi) = self.wavefunction_limit(e, &v);
            // `_process_limits`: a constant coordinate (no symbol, not
            // differentiable) is not a variable of integration.
            if !self.diff_wrt(&v)? && self.free_symbols(&v).is_empty() {
                let s = crate::display::to_str;
                return Err(Error::InvalidArgument(format!(
                    "Invalid limits given: (({}, {}, {}),)",
                    s(&v),
                    s(&lo),
                    s(&hi)
                )));
            }
            exp = self.integrate_limits(&exp, &[self.tuple(&[v, lo, hi])?])?;
        }
        self.sqrt(&exp)
    }
    fn wavefunction_is_normalized(&self, e: &Expr) -> Result<bool> {
        let n = self.wavefunction_norm(e)?;
        Ok(match n.as_number() {
            Some(x @ crate::Number::Float(_)) => x.to_f64() == 1.0,
            Some(_) => n.is_one(),
            None => false,
        })
    }
    fn wavefunction_normalize(&self, e: &Expr) -> Result<Expr> {
        let c = self.wavefunction_norm(e)?;
        if matches!(c.node(), Node::Special(Special::Infinity)) {
            return Err(Error::NotImplemented(
                "The function is not normalizable!".into(),
            ));
        }
        let mut args = vec![self.mul_(vec![self.pow_(&c, &self.integer(-1)), expr(e).clone()])];
        args.extend(e.args()[1..].iter().cloned());
        self.q_role_new(QRole::Wavefunction, args)
    }
    fn wavefunction_prob(&self, e: &Expr) -> Result<Expr> {
        let ex = expr(e);
        let mut args = vec![self.mul_(vec![ex.clone(), self.conjugate_(ex)])];
        args.extend(variables(e));
        self.q_role_new(QRole::Wavefunction, args)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumWavefunctionContextInternal {
    /// `Wavefunction.limits`: each variable with its bounds, `(-oo, oo)`
    /// when none are given (a later coordinate replacing an earlier one of
    /// the same variable, as in the dict SymPy builds).
    fn wavefunction_limits(&self, e: &Expr) -> Vec<(Expr, (Expr, Expr))>;
    fn wavefunction_limit(&self, e: &Expr, v: &Expr) -> (Expr, Expr);
    /// `Wavefunction._eval_derivative(symbol)`: the derivative of the
    /// functional form, with the same coordinates.
    fn wavefunction_derivative(&self, e: &Expr, s: &Expr) -> Result<Expr>;
    /// `Wavefunction._eval_conjugate()`.
    fn wavefunction_conjugate(&self, e: &Expr) -> Result<Expr>;
    /// `e._eval_derivative(s)` of a built-in quantum class defining it
    /// (`Wavefunction`, `DifferentialOperator`); `None` for the others.
    fn q_eval_derivative(&self, e: &Expr, s: &Expr) -> Option<Result<Expr>>;
    /// `DifferentialOperator._apply_operator_Wavefunction(func)`: the
    /// operator's expression at the wavefunction (evaluated), with the
    /// wavefunction's coordinates.
    fn differential_apply_wavefunction(&self, d: &Expr, func: &Expr) -> Result<Expr>;
    /// The built-in methods of `Wavefunction`.
    fn wavefunction_native(&self, role: QRole, e: &Expr, name: &str) -> Option<Result<QArg>>;
}

impl QuantumWavefunctionContextInternal for crate::Context {
    fn wavefunction_limits(&self, e: &Expr) -> Vec<(Expr, (Expr, Expr))> {
        let mut out: Vec<(Expr, (Expr, Expr))> = Vec::new();
        for (v, g) in variables(e).into_iter().zip(&e.args()[1..]) {
            let lim = if is_tuple(g) {
                (g.args()[1].clone(), g.args()[2].clone())
            } else {
                (
                    self.special(Special::NegativeInfinity),
                    self.special(Special::Infinity),
                )
            };
            match out.iter_mut().find(|(w, _)| *w == v) {
                Some(slot) => slot.1 = lim,
                None => out.push((v, lim)),
            }
        }
        out
    }
    fn wavefunction_limit(&self, e: &Expr, v: &Expr) -> (Expr, Expr) {
        let lims = self.wavefunction_limits(e);
        lims.into_iter()
            .find(|(w, _)| w == v)
            .map(|(_, l)| l)
            .expect("a variable of the wavefunction")
    }
    fn wavefunction_derivative(&self, e: &Expr, s: &Expr) -> Result<Expr> {
        let ex = expr(e);
        let d = match self.eval_derivative(ex, s)? {
            Some(d) => d,
            None => self.diff1(ex, s)?,
        };
        let mut args = vec![d];
        args.extend(e.args()[1..].iter().cloned());
        self.q_role_new(QRole::Wavefunction, args)
    }
    fn wavefunction_conjugate(&self, e: &Expr) -> Result<Expr> {
        let mut args = vec![self.conjugate_(expr(e))];
        args.extend(e.args()[1..].iter().cloned());
        self.q_role_new(QRole::Wavefunction, args)
    }
    fn q_eval_derivative(&self, e: &Expr, s: &Expr) -> Option<Result<Expr>> {
        if is(e, QRole::Wavefunction) {
            return Some(self.wavefunction_derivative(e, s));
        }
        if is(e, QRole::DifferentialOperator) {
            return Some((|| {
                let a = e.args();
                let d = self.derivative_(&a[0], vec![(s.clone(), self.one())], false)?;
                self.q_role_new(QRole::DifferentialOperator, vec![d, a[a.len() - 1].clone()])
            })());
        }
        None
    }
    fn differential_apply_wavefunction(&self, d: &Expr, func: &Expr) -> Result<Expr> {
        let a = d.args();
        let f = &a[a.len() - 1];
        let var: Vec<(Expr, bool)> = f.args().iter().map(|v| (v.clone(), true)).collect();
        let at = self.wavefunction_call(func, &var, &[])?;
        let new_expr = self.subs(&a[0], f, &at)?;
        let new_expr = self.doit(&new_expr)?;
        let mut args = vec![new_expr];
        args.extend(func.args()[1..].iter().cloned());
        self.q_role_new(QRole::Wavefunction, args)
    }
    fn wavefunction_native(&self, role: QRole, e: &Expr, name: &str) -> Option<Result<QArg>> {
        if role != QRole::Wavefunction {
            return None;
        }
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        match name {
            "variables" => Some(Ok(QArg::List(
                variables(e).into_iter().map(QArg::Expr).collect(),
            ))),
            "limits" => Some(Ok(QArg::List(
                self.wavefunction_limits(e)
                    .into_iter()
                    .map(|(v, (lo, hi))| {
                        QArg::List(vec![
                            QArg::Expr(v),
                            QArg::List(vec![QArg::Expr(lo), QArg::Expr(hi)]),
                        ])
                    })
                    .collect(),
            ))),
            "norm" => ex(self.wavefunction_norm(e)),
            "is_normalized" => Some(self.wavefunction_is_normalized(e).map(QArg::Bool)),
            "normalize" => ex(self.wavefunction_normalize(e)),
            "prob" => ex(self.wavefunction_prob(e)),
            "_eval_conjugate" => ex(self.wavefunction_conjugate(e)),
            "_eval_transpose" => Some(Ok(QArg::Expr(e.clone()))),
            _ => None,
        }
    }
}
