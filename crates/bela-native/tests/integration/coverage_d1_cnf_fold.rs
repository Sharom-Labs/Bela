//! Native-only CNF folds exercise the same registry and objects used by C.

use bela_core::Context;
use bela_native::object::{attr, dict, iter, list, slot};
use bela_native::{Ctx, NativeHost, Result, Value};

fn run(c: &Ctx<'_>, name: &str, values: Vec<Value>) -> Result<Value> {
    let op = bela_native::find(name).expect("registered operation");
    let args = bela_native::bind(op, values, Vec::<(String, Value)>::new())?;
    op.run(c, &args)
}

fn class() -> Value {
    Value::ClassIdentity(bela_native::ops::cnf_object::CNF.identity())
}

#[test]
fn native_fold_projects_exactly_in_distinct_contexts() -> Result<()> {
    for core in [Context::new(), Context::new()] {
        let c = Ctx::new(&core, &NativeHost);
        let a = core.symbol("a");
        let b = core.symbol("b");
        let left = run(&c, "CNF.to_CNF", vec![class(), Value::Expr(a.clone())])?;
        let right = run(&c, "CNF.to_CNF", vec![class(), Value::Expr(b.clone())])?;
        for (name, conjunction) in [("all_and", true), ("all_or", false)] {
            // ClassSpec must expose both class methods to native attribute
            // dispatch, not just to Python's descriptor installation.
            let result = attr::call(&c, &class(), name, vec![left.clone(), right.clone()])?;
            let projected = run(&c, "CNF.CNF_to_cnf", vec![class(), result])?;
            assert_eq!(
                c.sympify_expr(&projected)?,
                core.and_or(conjunction, vec![a.clone(), b.clone()])?
            );
            assert_eq!(iter::items(&c, &attr::get(&c, &left, "clauses")?)?.len(), 1);
            assert_eq!(
                iter::items(&c, &attr::get(&c, &right, "clauses")?)?.len(),
                1
            );
        }
    }
    Ok(())
}

#[test]
fn wire_container_copies_create_mutable_shallow_owners() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let child = Value::Shared(list::new(vec![]).object());
    for name in ["CNF.all_and", "CNF.all_or"] {
        let original = Value::List(vec![child.clone()]);
        let copied = run(&c, name, vec![class(), original.clone()])?;
        let state = list::of(&copied).expect("new mutable list");
        assert!(
            c.host
                .same_object(&child, &slot::get_item(&c, &copied, &Value::int(0))?)
        );
        list::append(&state, Value::None)?;
        assert_eq!(iter::items(&c, &original)?.len(), 1);
        assert_eq!(list::len(&state)?, 2);

        let key = Value::str("child");
        let original = Value::Dict(vec![(key.clone(), child.clone())]);
        let copied = run(&c, name, vec![class(), original.clone()])?;
        let state = dict::of(&copied).expect("new mutable dict");
        assert!(
            c.host
                .same_object(&child, &slot::get_item(&c, &copied, &key)?)
        );
        dict::set_item(&c, &state, Value::str("other"), Value::None)?;
        assert_eq!(iter::items(&c, &original)?.len(), 1);
        assert_eq!(dict::len(&c, &state)?, 2);
    }
    for value in [Value::List(vec![]), Value::Dict(vec![])] {
        let error = attr::call(&c, &value, "copy", vec![Value::None]).unwrap_err();
        assert_eq!(
            bela_native::error::exception_class(&error),
            Some("TypeError")
        );
    }
    Ok(())
}
