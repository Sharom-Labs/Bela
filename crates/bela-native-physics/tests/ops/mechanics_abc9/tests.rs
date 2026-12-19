use super::*;
use crate::object::base;
#[test]
fn abstract_allocation_and_pass_bodies() -> Result<()> {
    let c = crate::protocols::native_ctx();
    assert!(
        base::construct(
            &c,
            &Value::ClassIdentity(METHODS.identity()),
            vec![],
            vec![]
        )
        .is_err()
    );
    let args = crate::bind(&METHODS_Q, vec![Value::None], Vec::<(String, Value)>::new())?;
    assert!(METHODS_Q.run(&c, &args)?.is_none());
    assert!(METHODS_FORM_EOMS.run(&c, &args).is_err());
    Ok(())
}
