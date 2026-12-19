use super::*;
struct RecursiveOrigin(crate::shared::WeakObject);
impl std::fmt::Debug for RecursiveOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecursiveOrigin")
    }
}
impl Origin for RecursiveOrigin {
    fn read(&self) -> Result<Value> {
        Ok(Value::List(vec![Value::Shared(self.0.upgrade().unwrap())]))
    }
    fn write(&self, _value: &Value) -> Result<()> {
        Ok(())
    }
    fn object(&self) -> Value {
        Value::None
    }
}
#[test]
fn origin_projection_does_not_self_pin() {
    let state = new(Value::List(vec![])).unwrap();
    let weak = state.object().downgrade();
    attach(&state, Arc::new(RecursiveOrigin(weak.clone()))).unwrap();
    let projection = read(&state).unwrap();
    drop(projection);
    drop(state);
    assert!(!weak.is_alive());
}
#[test]
fn retained_alias_and_nested_ownership() {
    let value = own(Value::List(vec![Value::Tuple(vec![Value::int(3)])])).unwrap();
    let Value::Shared(object) = value else {
        panic!("owned list")
    };
    let state = object.typed::<Container>().unwrap();
    let alias = state.clone();
    write(&state, Value::List(vec![Value::int(4)])).unwrap();
    drop(state);
    assert_eq!(read(&alias).unwrap().py_repr().unwrap(), "[4]");
    let tuple = new(Value::Tuple(vec![])).unwrap();
    assert!(write(&tuple, Value::Tuple(vec![])).is_err());
}
