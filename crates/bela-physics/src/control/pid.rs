//! PID gains are instance metadata; Basic.args are (num, den, var).
use super::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Node, Result};
use std::sync::atomic::{AtomicI64, Ordering};
static NEXT_INSTANCE: AtomicI64 = AtomicI64::new(0);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ControlPidContext {
    fn control_pid_from_parts(&self, parts: Vec<Expr>, gains: Vec<Expr>) -> Result<Expr>;
}

impl ControlPidContext for crate::Context {
    fn control_pid_from_parts(&self, parts: Vec<Expr>, gains: Vec<Expr>) -> Result<Expr> {
        self.check_all(&gains)?;
        if parts.len() != 3 || gains.len() != 4 {
            return Err(Error::Type("invalid PID storage".into()));
        }
        self.control_new(C::TransferFunction, parts.clone())?;
        let mut raw = parts;
        raw.extend(gains);
        // Source PID construction is not cached; equal instances must keep
        // their independent mutable gain dictionaries when used as children.
        raw.push(self.int(NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed)));
        Ok(self.intern_physics(Node::Compound(
            crate::control::head::PID_CONTROLLER,
            raw.into(),
        )))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ControlPidContextInternal {
    fn control_pid_new(&self, args: Vec<Expr>) -> Result<Expr>;
}

impl ControlPidContextInternal for crate::Context {
    fn control_pid_new(&self, args: Vec<Expr>) -> Result<Expr> {
        if args.len() > 5 {
            return Err(Error::Type(
                "PIDController accepts at most 5 arguments".into(),
            ));
        }
        let mut vals = [
            self.symbol("kp"),
            self.symbol("ki"),
            self.symbol("kd"),
            self.zero(),
            self.symbol("s"),
        ];
        for (i, v) in args.into_iter().enumerate() {
            vals[i] = v;
        }
        let [kp, ki, kd, tf, var] = &vals[..] else {
            unreachable!()
        };
        let square = self.pow(var, &self.int(2))?;
        let t1 = self.mul_(vec![
            self.mul_(vec![kp.clone(), tf.clone()]),
            square.clone(),
        ]);
        let t2 = self.mul_(vec![kp.clone(), var.clone()]);
        let t3 = self.mul_(vec![self.mul_(vec![ki.clone(), tf.clone()]), var.clone()]);
        let t5 = self.mul_(vec![kd.clone(), square.clone()]);
        let num = self.add_(vec![
            self.add_(vec![
                self.add_(vec![self.add_(vec![t1, t2]), t3]),
                ki.clone(),
            ]),
            t5,
        ]);
        let den = self.add_(vec![self.mul_(vec![tf.clone(), square]), var.clone()]);
        self.control_pid_from_parts(vec![num, den, var.clone()], vals[..4].to_vec())
    }
}
