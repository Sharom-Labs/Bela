use super::*;

struct Cells;
impl crate::Host for Cells {
    fn closure_cell_value(&self, cell: &Value) -> Result<Option<Value>> {
        Ok((!matches!(cell, Value::None)).then(|| cell.clone()))
    }
}

#[test]
fn native_values_and_runtime_cells_have_distinct_load_paths() {
    let c = Ctx::new(bela_core::Context::global(), &Cells);
    assert!(matches!(
        closure_value(&c, &Value::Tuple(vec![Value::None]), 0, "rule").unwrap(),
        Value::None
    ));
    assert!(matches!(
        closure_value(&c, &Value::List(vec![Value::Bool(true)]), 0, "rule").unwrap(),
        Value::Bool(true)
    ));
    let error = closure_value(&c, &Value::List(vec![Value::None]), 0, "rule").unwrap_err();
    assert_eq!(crate::exception_class(&error), Some("NameError"));
    assert_eq!(
        crate::error_message(&error),
        "cannot access free variable 'rule' where it is not associated with a value in enclosing scope"
    );
    let attributes = crate::error::deferred_ref(&error)
        .unwrap()
        .source::<crate::error::ExceptionAttributes>()
        .unwrap();
    assert!(
        matches!(attributes.attributes.as_slice(), [("name", Value::Str(name))] if name.as_ref() == "rule")
    );
}
