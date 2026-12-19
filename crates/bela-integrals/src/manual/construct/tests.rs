use super::*;

/// Every class's schema names the fields `Rule::fields` lists.
#[test]
fn schemas_match_fields() {
    let ctx = crate::Context::new();
    crate::test_support::install_subsystems();
    let x = ctx.symbol("x");
    let leaf = Rule::from_fields("ConstantRule", Some(x.clone()), Some(x.clone()), vec![]).unwrap();
    for name in class_names() {
        let values = schema(name)
            .unwrap()
            .iter()
            .map(|(_, s)| match s {
                Slot::Expr => Value::Expr(x.clone()),
                Slot::Rule | Slot::OptRule => Value::Rule(leaf.clone()),
                Slot::Rules => Value::Rules(vec![leaf.clone()]),
                Slot::Exprs => Value::Exprs(vec![x.clone()]),
                Slot::Pairs => Value::Pairs(vec![(leaf.clone(), x.clone())]),
            })
            .collect();
        let r = Rule::from_fields(name, Some(x.clone()), Some(x.clone()), values).unwrap();
        assert_eq!(r.name(), name);
        let names: Vec<_> = r.fields().into_iter().map(|(k, _)| k).skip(2).collect();
        let want: Vec<_> = schema(name).unwrap().iter().map(|(k, _)| *k).collect();
        assert_eq!(names, want, "{name}");
    }
}
