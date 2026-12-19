//! `gate_sort` and `gate_simp`: bubble-sorting the gates of a circuit by
//! their commutation relations, and simplifying powers of gates.
#[allow(unused_imports)]
use crate::prelude::*;

use super::is_gate;
use crate::error::Error;
use crate::number::Number;
use crate::order::{compare, sympy_args};
use crate::quantum::qubit::int_of;
use crate::quantum::registry::{QRole, is};
use crate::{Context, Expr, Node, Result};

/// `e.as_base_exp()`.
fn base_exp(c: &Context, e: &Expr) -> (Expr, Expr) {
    match e.node() {
        Node::Pow([b, x]) => (b.clone(), x.clone()),
        _ => (e.clone(), c.one()),
    }
}

fn is_pow(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateSimpContext {
    /// `gate_sort(circuit)`.
    fn gate_sort(&self, circuit: &Expr) -> Result<Expr>;
    /// `gate_simp(circuit)`.
    fn gate_simp(&self, circuit: &Expr) -> Result<Expr>;
}

impl QuantumGateSimpContext for crate::Context {
    fn gate_sort(&self, circuit: &Expr) -> Result<Expr> {
        match circuit.node() {
            Node::Add(_) => return self.gate_sum(sympy_args(circuit), |t| self.gate_sort(t)),
            Node::Pow([b, x]) => return Ok(self.pow_(&self.gate_sort(b)?, x)),
            Node::Mul(_) => {}
            _ => return Ok(circuit.clone()),
        }
        let mut circuit = circuit.clone();
        let mut changes = true;
        while changes {
            changes = false;
            let a = sympy_args(&circuit);
            for i in 0..a.len().saturating_sub(1) {
                let ok = |x: &Expr| is_gate(x) || is_pow(x);
                if !(ok(&a[i]) && ok(&a[i + 1])) {
                    continue;
                }
                let (fb, fe) = base_exp(self, &a[i]);
                let (sb, se) = base_exp(self, &a[i + 1]);
                if compare(&fb, &sb) != std::cmp::Ordering::Greater {
                    continue;
                }
                let swapped = || {
                    let mut v = a[..i].to_vec();
                    v.push(a[i + 1].clone());
                    v.push(a[i].clone());
                    v.extend_from_slice(&a[i + 2..]);
                    self.mul_(v)
                };
                let comm = self.q_role_new(QRole::Commutator, vec![fb.clone(), sb.clone()])?;
                if self.doit(&comm)?.is_zero() {
                    circuit = swapped();
                    changes = true;
                    break;
                }
                let anti = self.q_role_new(QRole::AntiCommutator, vec![fb, sb])?;
                if self.doit(&anti)?.is_zero() {
                    let sign = self.pow_(&self.integer(-1), &self.mul_(vec![fe, se]));
                    circuit = self.mul_(vec![sign, swapped()]);
                    changes = true;
                    break;
                }
            }
        }
        Ok(circuit)
    }
    fn gate_simp(&self, circuit: &Expr) -> Result<Expr> {
        let mut circuit = self.gate_sort(circuit)?;
        let args: Vec<Expr> = match circuit.node() {
            Node::Add(_) => return self.gate_sum(sympy_args(&circuit), |t| self.gate_simp(t)),
            Node::Mul(_) => sympy_args(&circuit),
            Node::Pow([b, x]) => vec![self.pow_(&self.gate_simp(b)?, x)],
            _ => return Ok(circuit),
        };
        for (i, f) in args.iter().enumerate() {
            let Node::Pow([base, exp]) = f.node() else {
                continue;
            };
            let splice = |mid: Vec<Expr>| {
                let mut v = args[..i].to_vec();
                v.extend(mid);
                v.extend_from_slice(&args[i + 1..]);
                self.mul_(v)
            };
            let hxyz = [
                QRole::HadamardGate,
                QRole::XGate,
                QRole::YGate,
                QRole::ZGate,
            ];
            if hxyz.iter().any(|r| is(base, *r)) && exp.as_number().is_some() {
                let new = splice(vec![self.pow_(base, &self.mod2(exp)?)]);
                circuit = self.gate_simp(&new)?;
                break;
            }
            let step = if is(base, QRole::PhaseGate) {
                Some(QRole::ZGate)
            } else if is(base, QRole::TGate) {
                Some(QRole::PhaseGate)
            } else {
                None
            };
            if let Some(r) = step {
                let g = self.q_role_new(r, vec![base.args()[0].clone()])?;
                let new = splice(vec![
                    self.pow_(&g, &self.half_trunc(exp)?),
                    self.pow_(base, &self.mod2(exp)?),
                ]);
                circuit = self.gate_simp(&new)?;
                break;
            }
        }
        Ok(circuit)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumGateSimpContextInternal {
    /// `sum(f(t) for t in terms)`.
    fn gate_sum(&self, terms: Vec<Expr>, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr>;
    /// `x % 2` of a number exponent.
    fn mod2(&self, x: &Expr) -> Result<Expr>;
    /// `Integer(x/2)` of an integer exponent (truncated).
    fn half_trunc(&self, x: &Expr) -> Result<Expr>;
}

impl QuantumGateSimpContextInternal for crate::Context {
    fn gate_sum(&self, terms: Vec<Expr>, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
        let mut s = self.zero();
        for t in terms {
            s = self.add_(vec![s, f(&t)?]);
        }
        Ok(s)
    }
    fn mod2(&self, x: &Expr) -> Result<Expr> {
        self.mod_eval(x, &self.integer(2))
            .ok_or_else(|| Error::Type("unsupported operand for %".into()))
    }
    fn half_trunc(&self, x: &Expr) -> Result<Expr> {
        match x.as_number() {
            Some(Number::Integer(_)) => {
                let n = int_of(x).ok_or_else(|| Error::Overflow("exponent".into()))?;
                Ok(self.integer(n / 2))
            }
            _ => Err(Error::Type(format!(
                "Argument of Integer should be of numeric type, got {}.",
                crate::display::to_str(&self.div_(x, &self.integer(2)))
            ))),
        }
    }
}
