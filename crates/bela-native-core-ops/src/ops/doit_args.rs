//! `arg.doit(**hints)` for the arguments of an expression.
//!
//! `doit` calls the method of every argument, which may be a caller's. The
//! result for a native expression depends on it and the hints alone, so it is
//! kept while the outermost call runs, and an expression with many shared
//! parts is evaluated once per distinct part.

use crate::object::attr;
use crate::{Ctx, Result, Value};
use bela_core::Expr;
use bela_core::per_node::PerNode;
use std::cell::RefCell;

type Hints = Vec<(String, Value)>;

struct Running {
    hints: Hints,
    done: PerNode<Expr>,
}

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
}

/// Whether two calls have the same hints, as far as it is plain to see.
fn same_hints(c: &Ctx<'_>, a: &Hints, b: &Hints) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|((m, v), (n, w))| {
            m == n
                && match (v, w) {
                    (Value::None, Value::None) => true,
                    (Value::Bool(v), Value::Bool(w)) => v == w,
                    (Value::Int(v), Value::Int(w)) => v == w,
                    (Value::Foreign(_), Value::Foreign(_)) => {
                        c.host.same_object(v, w) && c.host.type_name(v) == "bool"
                    }
                    _ => false,
                }
        })
}

/// The scope of an outermost call.
struct Scope(Option<Option<Running>>);

impl Scope {
    fn enter(c: &Ctx<'_>, hints: &Hints) -> Self {
        RUNNING.with_borrow_mut(|running| {
            if running
                .as_ref()
                .is_some_and(|r| same_hints(c, &r.hints, hints))
            {
                return Scope(None);
            }
            let hints = hints.clone();
            let done = PerNode::default();
            Scope(Some(running.replace(Running { hints, done })))
        })
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        if let Some(outer) = self.0.take() {
            drop(RUNNING.replace(outer));
        }
    }
}

/// `[arg.doit(**hints) for arg in args]`, an argument that isn't a `Basic`
/// staying as it is unless `all`.
pub fn doit_args(c: &Ctx<'_>, args: Vec<Value>, hints: &Hints, all: bool) -> Result<Vec<Value>> {
    let _scope = Scope::enter(c, hints);
    args.into_iter()
        .map(|arg| {
            let expr = c.host.native_expression(&arg)?;
            if expr.is_none() && !all && c.host.basic_expr(&arg)?.is_none() {
                return Ok(arg);
            }
            let shared = expr.filter(|e| !e.args().is_empty() && !e.needs_host());
            let Some(shared) = shared else {
                return attr::call_kw(c, &arg, "doit", vec![], hints.clone());
            };
            let known = RUNNING.with_borrow_mut(|r| r.as_mut()?.done.get(&shared));
            if let Some(known) = known {
                return Ok(Value::Expr(known));
            }
            let dummies = bela_core::expr::dummy_count();
            let value = attr::call_kw(c, &arg, "doit", vec![], hints.clone())?;
            if let Some(new) = c.host.native_expression(&value)? {
                RUNNING.with_borrow_mut(|r| {
                    if let Some(r) = r {
                        r.done.keep_pure(&shared, &new, dummies);
                    }
                });
            }
            Ok(value)
        })
        .collect()
}
