//! Runtime-free registry tests of predicate filtering and immediate arguments.
use bela_core::{Context, predicate::Pred};
use bela_native::object::{attr, base, iter};
use bela_native::{Ctx, NativeHost, Result, Value};

fn run(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let op =
        bela_native::find("get_all_pred_and_expr_from_enc_cnf").expect("registered operation");
    op.run(
        c,
        &bela_native::bind(op, values, Vec::<(String, Value)>::new())?,
    )
}

fn encoded(c: &Ctx<'_>, keys: Vec<Value>) -> Result<Value> {
    let object = base::construct(
        c,
        &Value::ClassIdentity(bela_native::ops::encoded_cnf::ENCODED.identity()),
        vec![],
        vec![],
    )?;
    let encoding = keys
        .into_iter()
        .enumerate()
        .map(|(i, key)| (key, Value::int(i as i64 + 1)))
        .collect();
    attr::set(c, &object, "encoding", Value::Dict(encoding))?;
    Ok(object)
}

#[test]
fn native_filter_and_immediate_arguments_support_binary_and_undefined_predicates() -> Result<()> {
    for core in [Context::new(), Context::new()] {
        let c = Ctx::new(&core, &NativeHost);
        let x = core.symbol("x");
        let y = core.symbol("y");
        let sum = core.add([x.clone(), y.clone()])?;
        let unary = core.applied(&core.predicate(Pred::Positive), &[sum.clone()]);
        let binary = core.applied(&core.predicate(Pred::Eq), &[x.clone(), y.clone()]);
        let custom = core.applied(
            &core.undefined_predicate("P"),
            &[x.clone(), y.clone(), sum.clone()],
        );
        let keys = vec![
            unary.clone(),
            binary.clone(),
            custom.clone(),
            x.clone(),
            core.predicate(Pred::Positive),
            core.boolean(true),
        ];
        let object = encoded(&c, keys.into_iter().map(Value::Expr).collect())?;
        let Value::Tuple(result) = run(&c, vec![object.clone()])? else {
            panic!("tuple result")
        };
        let predicates = iter::items(&c, &result[0])?;
        let expressions = iter::items(&c, &result[1])?;
        let expected = [unary, binary, custom];
        assert_eq!(predicates.len(), expected.len());
        for value in predicates {
            assert!(expected.contains(&c.sympify_expr(&value)?));
        }
        assert_eq!(expressions.len(), 3);
        for value in expressions {
            assert!([x.clone(), y.clone(), sum.clone()].contains(&c.sympify_expr(&value)?));
        }
        assert_eq!(
            iter::items(&c, &attr::get(&c, &object, "encoding")?)?.len(),
            6
        );
    }
    Ok(())
}
