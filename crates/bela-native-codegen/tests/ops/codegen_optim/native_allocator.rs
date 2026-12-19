//! Inherited allocator values with concrete code-generation class metadata.
use crate::object::{attr, base};
use crate::ops::codegen_optim::{OPTIMIZATION, REPLACE_OPTIM};
use crate::{Host, Value};

#[test]
fn inherited_object_new_is_an_unbound_callable() {
    let c = crate::protocols::native_ctx();
    let parent = Value::ClassIdentity(OPTIMIZATION.identity());
    let child = Value::ClassIdentity(REPLACE_OPTIM.identity());
    let new = attr::get(&c, &parent, "__new__").unwrap();
    let allocated = base::construct(&c, &new, vec![child.clone()], vec![]).unwrap();
    assert!(
        crate::NativeHost.same_object(&crate::NativeHost.class_of(&allocated).unwrap(), &child)
    );
    assert!(attr::get(&c, &allocated, "cost_function").is_err());
    assert!(base::construct(&c, &new, vec![], vec![]).is_err());
}
