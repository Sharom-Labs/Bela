//! Full-registry NativeHost checks: no Python runtime or expression transport.
use bela_core::{Context, predicate::Pred};
use bela_native::object::{attr, base, class::ClassSpec, iter};
use bela_native::{Ctx, NativeHost, Result, Value};

fn run(c: &Ctx<'_>, name: &str, values: Vec<Value>) -> Result<Value> {
    let op = bela_native::find(name).expect("registered operation");
    op.run(
        c,
        &bela_native::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}

fn object(c: &Ctx<'_>, class: &'static ClassSpec, args: Vec<Value>) -> Result<Value> {
    base::construct(c, &Value::ClassIdentity(class.identity()), args, vec![])
}

fn project(c: &Ctx<'_>, value: Value) -> Result<bela_core::Expr> {
    let value = run(
        c,
        "CNF.CNF_to_cnf",
        vec![
            Value::ClassIdentity(bela_native::ops::cnf_object::CNF.identity()),
            value,
        ],
    )?;
    c.sympify_expr(&value)
}

#[test]
fn native_distribution_of_nested_nnf_and_shallow_literal_identity() -> Result<()> {
    use bela_native::ops::{
        literal_object::LITERAL,
        tier1_nnf::{AND, OR},
    };
    for core in [Context::new(), Context::new()] {
        let c = Ctx::new(&core, &NativeHost);
        let (x, y, z) = (core.symbol("x"), core.symbol("y"), core.symbol("z"));
        let lit = |e| object(&c, &LITERAL, vec![Value::Expr(e)]);
        let literal = lit(x.clone())?;
        let leaf = run(&c, "distribute_AND_over_OR", vec![literal.clone()])?;
        let clauses = iter::items(&c, &attr::get(&c, &leaf, "clauses")?)?;
        let values = iter::items(&c, &clauses[0])?;
        assert!(c.host.same_object(&literal, &values[0]));
        let left = object(&c, &AND, vec![lit(x.clone())?, lit(y.clone())?])?;
        let right = object(&c, &AND, vec![lit(y.clone())?, lit(z.clone())?])?;
        let expr = object(&c, &OR, vec![left, right])?;
        let result = run(&c, "distribute_AND_over_OR", vec![expr])?;
        let expected = core.and_or(
            true,
            vec![
                core.and_or(false, vec![x.clone(), y.clone()])?,
                core.and_or(false, vec![x, z.clone()])?,
                y.clone(),
                core.and_or(false, vec![y, z])?,
            ],
        )?;
        assert_eq!(project(&c, result)?, expected);
    }
    Ok(())
}

#[test]
fn native_rcall_reaches_registered_method_and_applies_predicate() -> Result<()> {
    use bela_native::ops::{cnf_object::CNF, literal_object::LITERAL};
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let literal = object(
        &c,
        &LITERAL,
        vec![Value::Expr(core.predicate(Pred::Positive))],
    )?;
    let value = run(&c, "distribute_AND_over_OR", vec![literal])?;
    let before = project(&c, value.clone())?;
    let x = core.symbol("x");
    let result = attr::call(&c, &value, "rcall", vec![Value::Expr(x.clone())])?;
    assert_eq!(project(&c, value)?, before);
    let projected = project(&c, result)?;
    let direct = run(
        &c,
        "CNF.to_CNF",
        vec![
            Value::ClassIdentity(CNF.identity()),
            Value::Expr(projected.clone()),
        ],
    )?;
    assert_eq!(project(&c, direct)?, projected);
    assert_eq!(projected, core.q(Pred::Positive, &[x]));
    assert_ne!(projected, before);
    Ok(())
}

#[test]
fn native_lazy_class_lookup_fails_before_evaluating_arguments() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let class = Value::ClassIdentity(bela_native::ops::cnf_object::CNF.identity());
    let evaluated = std::cell::Cell::new(false);
    let result = attr::call_lazy(&c, &class, "missing_method", || {
        evaluated.set(true);
        Ok(vec![])
    });
    assert!(result.is_err());
    assert!(!evaluated.get());
    Ok(())
}

#[test]
fn native_cyclic_nnf_is_bounded_without_stack_overflow() -> Result<()> {
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    let expr = object(&c, &bela_native::ops::tier1_nnf::AND, vec![])?;
    attr::set(&c, &expr, "_args", Value::Tuple(vec![expr.clone()]))?;
    let error = run(&c, "distribute_AND_over_OR", vec![expr.clone()]).unwrap_err();
    assert!(
        bela_native::error::error_message(&error).starts_with("maximum recursion depth exceeded"),
        "{error:?}"
    );
    // Remove the deliberate reference cycle and clear the core's deferred trip.
    attr::set(&c, &expr, "_args", Value::Tuple(vec![]))?;
    let _ = bela_core::take_deferred_error();
    Ok(())
}

#[test]
fn native_set_hash_errors_have_operand_context_but_plain_hash_does_not() -> Result<()> {
    use bela_native::object::{key, set};
    let core = Context::new();
    let c = Ctx::new(&core, &NativeHost);
    for (value, outer, inner) in [
        (Value::List(vec![]), "list", "list"),
        (Value::Dict(vec![]), "dict", "dict"),
        (Value::Tuple(vec![Value::List(vec![])]), "tuple", "list"),
    ] {
        let plain = format!("unhashable type: '{inner}'");
        let expected = format!("cannot use '{outer}' as a set element ({plain})");
        assert_eq!(
            bela_native::error::error_message(&key::hash(&value).unwrap_err()),
            plain
        );
        for flavor in [set::Flavor::Set, set::Flavor::FrozenSet] {
            let error = set::from_items(&c, flavor, vec![value.clone()]).unwrap_err();
            assert_eq!(bela_native::error::error_message(&error), expected);
        }
        let empty = set::new(&c, set::Flavor::Set)?;
        let error = set::contains(&c, &empty, &value).unwrap_err();
        assert_eq!(bela_native::error::error_message(&error), expected);
        let error = set::add(&c, &empty, value).unwrap_err();
        assert_eq!(bela_native::error::error_message(&error), expected);
    }
    Ok(())
}
