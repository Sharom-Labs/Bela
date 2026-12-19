use super::*;

#[test]
fn class_and_shape_indexes_preserve_linear_lookup() {
    for class in all() {
        assert_eq!(
            spec(class.key).map(|value| value as *const ClassSpec),
            all()
                .find(|value| value.key == class.key)
                .map(|value| value as *const ClassSpec),
        );
        assert_eq!(
            shape(class).map(|value| value as *const Shape),
            shapes()
                .find(|value| std::ptr::eq(value.class, class))
                .map(|value| value as *const Shape),
        );
    }
    for registered in shapes() {
        assert_eq!(
            shape(registered.class).map(|value| value as *const Shape),
            shapes()
                .find(|value| std::ptr::eq(value.class, registered.class))
                .map(|value| value as *const Shape),
        );
    }
    assert!(spec("__missing_class_index_probe__").is_none());
}

#[test]
fn method_index_matches_declaration_and_table_precedence() {
    for class in all() {
        let names: std::collections::HashSet<_> = class
            .methods
            .iter()
            .copied()
            .chain(crate::ops::methods_of(class.name))
            .map(Op::short_name)
            .chain(std::iter::once("__missing_method_index_probe__"))
            .collect();
        for name in names {
            let expected = class
                .methods
                .iter()
                .copied()
                .find(|op| op.short_name() == name)
                .or_else(|| {
                    crate::ops::methods_of(class.name).find(|op| {
                        op.short_name() == name
                            && op
                                .sympy
                                .rsplit_once('.')
                                .is_some_and(|(owner, _)| owner == class.key)
                    })
                });
            assert_eq!(
                class.method(name).map(|op| op as *const Op),
                expected.map(|op| op as *const Op),
                "{}.{}",
                class.key,
                name,
            );
        }
    }
}
