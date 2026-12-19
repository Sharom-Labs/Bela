use super::*;
use crate::object::callable::{Function, function, function_of};
use crate::op::{Op, Ty, pos};

#[test]
fn local_functions_are_atomic_in_both_copy_modes() {
    static BODY: Op = Op::function(
        "copy_test",
        "copy_test",
        &[pos("captures", Ty::Any)],
        Ty::Any,
        |_, _| Ok(Value::None),
    );
    let c = crate::protocols::native_ctx();
    let cell = list::new(vec![Value::int(1)]);
    let f = function(Function {
        op: &BODY,
        captures: Value::Tuple(vec![Value::Shared(cell.object())]),
        capture_names: &["cell"],
        defaults: vec![],
        name: "<lambda>",
        qualname: "source.<locals>.<lambda>",
        module: "test",
    });
    for copy in [shallow(&c, &f).unwrap(), deep(&c, &f).unwrap()] {
        assert!(matches!((&f, &copy), (Value::Shared(a), Value::Shared(b)) if a.is(b)));
        let captures = function_of(&copy).unwrap().captures;
        assert!(
            matches!(captures, Value::Tuple(v) if matches!(&v[0], Value::Shared(o) if o.is(&cell.object())))
        );
    }
}
