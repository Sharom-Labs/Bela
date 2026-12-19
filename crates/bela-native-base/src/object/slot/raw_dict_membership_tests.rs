use super::*;

#[test]
fn raw_dict_membership_hashes_even_when_empty() -> Result<()> {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    for entries in [vec![], vec![(Value::int(0), Value::None)]] {
        for (key, kind) in [
            (Value::List(vec![]), "list"),
            (Value::Dict(vec![]), "dict"),
            (Value::Tuple(vec![Value::List(vec![])]), "tuple"),
        ] {
            let error = contains(&c, &Value::Dict(entries.clone()), &key).unwrap_err();
            assert_eq!(crate::error::exception_class(&error), Some("TypeError"));
            let inner = if kind == "dict" { "dict" } else { "list" };
            assert_eq!(
                crate::error::error_message(&error),
                format!("cannot use '{kind}' as a dict key (unhashable type: '{inner}')")
            );
        }
    }
    Ok(())
}

#[test]
fn raw_dict_membership_uses_normal_dictionary_keys() -> Result<()> {
    let core = bela_core::Context::new();
    let c = Ctx::new(&core, &crate::NativeHost);
    let mapping = Value::Dict(vec![(Value::int(1), Value::None)]);
    assert!(contains(&c, &mapping, &Value::int(1))?);
    assert!(!contains(&c, &mapping, &Value::int(2))?);
    assert!(!contains(&c, &mapping, &Value::str("1"))?);
    Ok(())
}
