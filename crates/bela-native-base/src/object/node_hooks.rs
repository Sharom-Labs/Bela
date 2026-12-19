//! A Basic-backed class's registered `_eval_subs` and `_eval_derivative`
//! as its native node class's hooks (G26, contract A7.3f).
//!
//! Core's `subs` and `diff` work on nodes. A runtime's node class calls
//! the Python class's methods (`bela-py`'s `opaque_hook`); a node made
//! natively (a C caller's instance) is of [`super::class::node_class`],
//! whose hooks are these: the table method runs on the node's instance
//! (a live one when there is one, else a fresh instance on the node), and
//! its result is projected back to a node. An error the method raises is
//! deferred to the caller, as an error raised in `eval` is.
use bela_core::Expr;
use bela_core::opaque::{OpaqueDef, hooks};

use super::class::{ClassSpec, find_method};
use crate::{Op, Value};

/// The native node definition of `spec`.
pub struct NodeHooks {
    pub spec: &'static ClassSpec,
}

/// The hook bits `spec`'s registered methods give its node class.
pub fn bits(spec: &'static ClassSpec) -> u32 {
    let mut bits = 0;
    if find_method(spec, "_eval_subs").is_some() {
        bits |= hooks::SUBS;
    }
    if find_method(spec, "_eval_derivative").is_some() {
        bits |= hooks::DERIVATIVE;
    }
    bits
}

impl NodeHooks {
    /// `op(instance, *args)` on `e`'s instance, projected to a node; None
    /// for a `None` result (no answer) or an error (deferred).
    fn call(&self, name: &str, e: &Expr, args: &[&Expr]) -> Option<Expr> {
        let op: &'static Op = find_method(self.spec, name)?;
        let c = crate::protocols::native_ctx();
        let this = super::instance::for_node(self.spec, e);
        let positional = std::iter::once(this)
            .chain(args.iter().map(|a| Value::Expr((*a).clone())))
            .collect();
        let result = crate::bind(op, positional, std::iter::empty::<(&str, Value)>())
            .and_then(|bound| op.run(&c, &bound))
            .and_then(|v| {
                if v.is_none() {
                    Ok(None)
                } else {
                    c.basic(&v).map(Some)
                }
            });
        match result {
            Ok(r) => r,
            Err(err) => {
                bela_core::defer_error(match err {
                    crate::NativeError::Core(e) => e,
                    other => bela_core::Error::Type(other.to_string()),
                });
                None
            }
        }
    }
}

impl OpaqueDef for NodeHooks {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Option<Expr> {
        self.call("_eval_subs", e, &[old, new])
    }

    fn derivative(&self, e: &Expr, s: &Expr) -> Option<Expr> {
        self.call("_eval_derivative", e, &[s])
    }
}
