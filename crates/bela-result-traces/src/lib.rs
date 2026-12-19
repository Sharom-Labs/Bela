//! Native-only rewrite observations. Ordinary algorithms never consult this recorder.
use std::cell::{Cell, RefCell};
use bela_core::{Expr, Result};
pub mod check;
mod json;
pub mod report;
pub use json::MAX_JSON_BYTES;
/// Install the ball evaluator's kernel hooks (the certified sign test).
/// Re-exported here so that `bela-simplify`'s install reaches it without a
/// new dependency edge.
pub use bela_ball_eval::install as install_ball_eval;
pub const SCHEMA: u32 = 1;
pub const MAX_STEPS: usize = 10_000;
#[derive(Clone, Debug)]
pub enum Condition {
    Defined(Expr),
    RulePreconditions(String),
}
#[derive(Clone, Debug)]
pub struct Step {
    pub rule: String,
    pub pass: String,
    pub before: Expr,
    pub after: Expr,
    pub conditions: Vec<Condition>,
    pub parameters: Vec<(String, String)>,
}
#[derive(Clone, Debug)]
pub struct Trace {
    pub original: Expr,
    pub result: Expr,
    pub steps: Vec<Step>,
    pub truncated: bool,
}
#[derive(Default)]
struct Buffer {
    steps: Vec<Step>,
    truncated: bool,
}
thread_local! { static ACTIVE: RefCell<Option<Buffer>> = const { RefCell::new(None) }; static TOUCHES: Cell<u64> = const {Cell::new(0)}; }

/// Diagnostics: incremented at every recorder entry, even without an active session.
pub fn recorder_entries() -> u64 {
    TOUCHES.get()
}
/// A trace session on this thread. Its buffer can't reach a parallel
/// region's workers, so regions run serially while it is open (T0720).
struct Session {
    saved: Option<Buffer>,
    _serial: bela_core::par::SerialScope,
}
impl Session {
    fn enter() -> Self {
        TOUCHES.set(TOUCHES.get() + 1);
        Self {
            saved: ACTIVE.with(|s| s.replace(Some(Buffer::default()))),
            _serial: bela_core::par::SerialScope::enter(),
        }
    }
    fn take(&self) -> Buffer {
        ACTIVE.with(|s| s.borrow_mut().take().unwrap_or_default())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        ACTIVE.with(|s| {
            s.replace(self.saved.take());
        });
    }
}
/// Nested sessions and panic unwinding restore the caller's buffer.
pub fn capture(original: &Expr, f: impl FnOnce() -> Result<Expr>) -> Result<Trace> {
    let session = Session::enter();
    let result = f()?;
    let buffer = session.take();
    Ok(Trace {
        original: original.clone(),
        result,
        steps: buffer.steps,
        truncated: buffer.truncated,
    })
}
/// Finish with the selected invocation result, even for a no-op or a full buffer.
/// Earlier events are local candidates, not necessarily a derivation chain.
pub fn capture_result(
    original: &Expr,
    pass: &str,
    f: impl FnOnce() -> Result<Expr>,
) -> Result<Trace> {
    let mut trace = capture(original, f)?;
    if trace.steps.len() == MAX_STEPS {
        trace.steps.pop();
        trace.truncated = true;
    }
    trace.steps.push(Step {
        rule: format!("{pass}.selected_result"),
        pass: pass.into(),
        before: original.clone(),
        after: trace.result.clone(),
        conditions: vec![
            Condition::Defined(original.clone()),
            Condition::Defined(trace.result.clone()),
            Condition::RulePreconditions(format!("{pass}.selected_result")),
        ],
        parameters: vec![],
    });
    Ok(trace)
}
pub trait Observed {
    fn expression(&self) -> Option<&Expr>;
}
impl Observed for Expr {
    fn expression(&self) -> Option<&Expr> {
        Some(self)
    }
}
impl Observed for Result<Expr> {
    fn expression(&self) -> Option<&Expr> {
        self.as_ref().ok()
    }
}
pub fn record<T: Observed>(
    pass: &str,
    rule: &str,
    before: &Expr,
    after: &T,
    parameters: Vec<(String, String)>,
) {
    record_lazy(pass, rule, before, after, || parameters);
}

/// For generated trace-only methods. Format parameters only for retained
/// events. The formatter must not call back into the recorder.
pub fn record_lazy<T: Observed>(
    pass: &str,
    rule: &str,
    before: &Expr,
    after: &T,
    parameters: impl FnOnce() -> Vec<(String, String)>,
) {
    TOUCHES.set(TOUCHES.get() + 1);
    let Some(after) = after.expression().filter(|after| *after != before) else {
        return;
    };
    ACTIVE.with(|s| {
        let mut state = s.borrow_mut();
        let Some(b) = state.as_mut() else { return };
        if b.steps.len() >= MAX_STEPS {
            b.truncated = true;
            return;
        }
        b.steps.push(Step {
            rule: rule.into(),
            pass: pass.into(),
            before: before.clone(),
            after: after.clone(),
            conditions: vec![
                Condition::Defined(before.clone()),
                Condition::Defined(after.clone()),
                Condition::RulePreconditions(rule.into()),
            ],
            parameters: parameters(),
        });
    });
}
impl Trace {
    pub fn text(&self, _ctx: &bela_core::Context) -> String {
        self.text_with(Expr::to_string)
    }

    /// Format the readable packet, allowing adapters to reuse the same
    /// expression strings in their structured result.
    pub fn text_with<T: std::fmt::Display>(&self, mut render: impl FnMut(&Expr) -> T) -> String {
        use std::fmt::Write as _;

        let mut out = format!(
            "Trace v{SCHEMA}: {} -> {} (completeness: unknown)\n",
            render(&self.original),
            render(&self.result),
        );
        for (i, s) in self.steps.iter().enumerate() {
            writeln!(
                out,
                "{i}: [{}] {}: {} -> {} (defined on both sides; rule preconditions unproved) {:?}",
                s.pass,
                s.rule,
                render(&s.before),
                render(&s.after),
                s.parameters,
            )
            .expect("writing to a String cannot fail");
        }
        if self.truncated {
            out.push_str("TRUNCATED\n");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::{Context, Func, Node, Number, Special};
    fn step(before: Expr, after: Expr) -> Step {
        Step {
            rule: "test.identity".into(),
            pass: "test".into(),
            conditions: vec![
                Condition::Defined(before.clone()),
                Condition::Defined(after.clone()),
            ],
            before,
            after,
            parameters: vec![],
        }
    }
    #[test]
    fn sessions_restore_nested_buffers_and_unwind() {
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.integer(1);
        let outer = capture(&x, || {
            record("test", "outer.one", &x, &y, vec![]);
            let inner = capture(&x, || {
                record("test", "inner", &x, &y, vec![]);
                Ok(y.clone())
            })?;
            assert_eq!(inner.steps.len(), 1);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = capture(&x, || -> Result<Expr> { panic!("intentional unwind") });
            }));
            record("test", "outer.two", &x, &y, vec![]);
            Ok(y.clone())
        })
        .unwrap();
        assert_eq!(outer.steps.len(), 2);
        assert_eq!(outer.steps[1].rule, "outer.two");
        let empty = capture(&x, || Ok(x.clone())).unwrap();
        assert!(empty.steps.is_empty());
    }
    #[test]
    fn storage_is_bounded_and_explicitly_truncated() {
        let c = Context::new();
        let a = c.integer(1);
        let b = c.integer(2);
        let trace = capture(&a, || {
            for _ in 0..MAX_STEPS + 1 {
                record("test", "overflow", &a, &b, vec![]);
            }
            Ok(b.clone())
        })
        .unwrap();
        assert_eq!(trace.steps.len(), MAX_STEPS);
        assert!(trace.truncated);
    }
    #[test]
    fn certified_checker_finds_false_steps_and_does_not_call_sampling_a_proof() {
        let c = Context::new();
        let x = c.symbol("x");
        let wrong = c.add_(vec![x.clone(), c.integer(1)]);
        let trace = Trace {
            original: x.clone(),
            result: wrong.clone(),
            steps: vec![step(x, wrong)],
            truncated: false,
        };
        let report = check::check(&c, &trace, check::Options::default()).unwrap();
        assert_eq!(report.steps[0].status, "counterexample");
        let witness = &report.steps[0].samples[0];
        assert_eq!(witness.substitutions.len(), 1);
        assert!(witness.reason.contains("certified"));
        let again = check::check(&c, &trace, check::Options::default()).unwrap();
        assert_eq!(
            again.steps[0].samples[0].substitutions,
            witness.substitutions
        );
    }
    #[test]
    fn near_cancellation_requires_adaptive_precision_and_detects_nonzero_residual() {
        let c = Context::new();
        let half = c.intern(Node::Number(Number::rational(1.into(), 2.into()).unwrap()));
        let root = c.intern(Node::Pow([c.integer(163), half]));
        let arg = c.intern(Node::Mul(
            vec![c.special(Special::Pi), root].into_boxed_slice(),
        ));
        let exp = c.intern(Node::Func(Func::Exp, vec![arg].into_boxed_slice()));
        let residual = c.intern(Node::Add(
            vec![exp, c.integer(-262537412640768744i64)].into_boxed_slice(),
        ));
        let trace = Trace {
            original: c.integer(0),
            result: residual.clone(),
            steps: vec![step(c.integer(0), residual)],
            truncated: false,
        };
        let low = check::check(
            &c,
            &trace,
            check::Options {
                samples: 1,
                max_bits: 64,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(low.steps[0].status, "unknown");
        let high = check::check(
            &c,
            &trace,
            check::Options {
                samples: 1,
                max_bits: 512,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(high.steps[0].status, "counterexample");
        assert!(high.steps[0].samples[0].bits > 64);
    }
    #[test]
    fn unsupported_domains_assumptions_and_singular_points_are_unknown() {
        let c = Context::new();
        let x = c
            .symbol_with("x", &[(bela_core::assume::Fact::Irrational, true)])
            .unwrap();
        let t = Trace {
            original: x.clone(),
            result: x.clone(),
            steps: vec![step(x.clone(), x)],
            truncated: false,
        };
        assert_eq!(
            check::check(&c, &t, check::Options::default())
                .unwrap()
                .steps[0]
                .status,
            "unknown"
        );
        let pole = c.intern(Node::Pow([c.integer(0), c.integer(-1)]));
        let t = Trace {
            original: pole.clone(),
            result: c.integer(1),
            steps: vec![step(pole, c.integer(1))],
            truncated: false,
        };
        assert_eq!(
            check::check(&c, &t, check::Options::default())
                .unwrap()
                .steps[0]
                .status,
            "unknown"
        );
    }
    #[test]
    fn tight_overlap_still_refines_to_find_a_tiny_false_step() {
        let c = Context::new();
        let tiny = c.intern(Node::Number(
            Number::rational(
                1.into(),
                bela_core::Integer::from_big(bela_ball_eval::Int::from(10).pow(30)),
            )
            .unwrap(),
        ));
        let after = c.intern(Node::Add(vec![c.integer(1), tiny].into_boxed_slice()));
        let trace = Trace {
            original: c.integer(1),
            result: after.clone(),
            steps: vec![step(c.integer(1), after)],
            truncated: false,
        };
        let report = check::check(
            &c,
            &trace,
            check::Options {
                samples: 1,
                max_bits: 512,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(report.steps[0].status, "counterexample");
        assert!(report.steps[0].samples[0].bits > 64);
    }
}
