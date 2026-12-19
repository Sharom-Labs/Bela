//! Isolated service probe: deep traversal and error propagation stay kernel-owned.
use std::sync::Mutex;

use bela_core::rewrite::{Target, rules};
use bela_core::{Context, Error, Expr, Func, Node, Result};

static VISITS: Mutex<Vec<Func>> = Mutex::new(Vec::new());

fn probe(_: &Context, expr: &Expr, args: &[Expr], target: Target) -> Result<Option<Expr>> {
    let Node::Func(f, _) = expr.node() else {
        return Ok(None);
    };
    VISITS.lock().unwrap().push(*f);
    if target == Target::Log {
        return Err(Error::InvalidArgument("subject rewrite probe".into()));
    }
    if *f == Func::Sin {
        return Ok(Some(args[0].clone()));
    }
    Ok(None)
}

pub(super) fn rewritten_arguments_flow_inside_out_and_errors_stop_the_walk() {
    rules::register_subject_rewrite(probe);
    let c = Context::new();
    let x = c.symbol("x");
    let inner = c.intern(Node::Func(Func::Sin, vec![x.clone()].into()));
    let outer = c.intern(Node::Func(Func::Cos, vec![inner.clone()].into()));
    assert_eq!(
        c.rewrite(&outer, Target::Exp).unwrap(),
        c.func_(Func::Cos, vec![x.clone()])
    );
    assert_eq!(*VISITS.lock().unwrap(), vec![Func::Sin, Func::Cos]);
    VISITS.lock().unwrap().clear();
    assert!(matches!(
        c.rewrite(&outer, Target::Log),
        Err(Error::InvalidArgument(message)) if message == "subject rewrite probe"
    ));
    assert_eq!(*VISITS.lock().unwrap(), vec![Func::Sin]);
    // rewrite_node does not recursively rewrite its supplied arguments.
    VISITS.lock().unwrap().clear();
    assert_eq!(
        c.rewrite_node(&inner, std::slice::from_ref(&outer), Target::Exp)
            .unwrap(),
        Some(outer)
    );
    assert_eq!(*VISITS.lock().unwrap(), vec![Func::Sin]);
}
