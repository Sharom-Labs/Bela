use super::*;
static NE: Op = Op::method(
    "ProbeName.__ne__",
    "probe.Name.__ne__",
    "ProbeName",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::Bool(false)),
);
static NAME: ClassSpec = ClassSpec {
    key: "probe.Name",
    name: "ProbeName",
    module: "probe",
    properties: &[],
    methods: &[&NE],
};
#[test]
fn source_primitive_type_equality() -> Result<()> {
    let c = crate::protocols::native_ctx();
    let args = crate::bind(
        &EQ,
        vec![Value::None, Value::None],
        Vec::<(String, Value)>::new(),
    )?;
    let error = EQ.run(&c, &args).unwrap_err();
    assert_eq!(
        error.to_string(),
        "'NoneType' object has no attribute 'name'"
    );
    Ok(())
}
#[test]
fn source_ne_on_replaced_private_name() -> Result<()> {
    let c = crate::protocols::native_ctx();
    let name = Value::Shared(crate::object::instance::new(&NAME, NAME.identity()).object());
    let spec = &crate::ops::named_mixin9::CLASS;
    let obj = Value::Shared(crate::object::instance::new(spec, spec.identity()).object());
    attr::set(&c, &obj, "_name", Value::str("baseline"))?;
    let baseline = crate::bind(
        &EQ,
        vec![obj.clone(), obj.clone()],
        Vec::<(String, Value)>::new(),
    )?;
    assert!(matches!(EQ.run(&c, &baseline)?, Value::Bool(true)));
    let direct = crate::bind(
        &NE,
        vec![name.clone(), name.clone()],
        Vec::<(String, Value)>::new(),
    )?;
    assert!(matches!(NE.run(&c, &direct)?, Value::Bool(false)));
    attr::set(&c, &obj, "_name", name)?;
    let args = crate::bind(&EQ, vec![obj.clone(), obj], Vec::<(String, Value)>::new())?;
    let result = EQ.run(&c, &args)?;
    assert!(
        matches!(result, Value::Bool(true)),
        "Source calls Name.__ne__ returning False even for the same object; got {result:?}"
    );
    Ok(())
}
