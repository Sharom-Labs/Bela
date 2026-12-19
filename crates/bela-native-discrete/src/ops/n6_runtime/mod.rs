//! Owner policy formerly embedded in NativeHost's call/attribute defaults.
use crate::registry::{NativeConstructor, RuntimeExtensions};
use crate::Value;
use super::combinatorics::{group_state, objects};

static RUNTIME: RuntimeExtensions = RuntimeExtensions {
    payloads: &[
        crate::free_groups::GROUP.descriptor(),
        crate::free_groups::WORD.descriptor(),
        objects::OBJECT.descriptor(),
    ],
    capabilities: &[
        &crate::free_groups::GROUP_FACTORY,
        &crate::free_groups::WORD_TEST,
    ],
    native_constructors: &[
        NativeConstructor {
            accepts: |value| matches!(value, Value::Class(name) if objects::supported(name))
                || matches!(value, Value::Builtin("GrayCode._at_rank")),
            construct: |ctx, class, arguments| match class {
                Value::Class(name) => objects::construct(ctx, name, arguments),
                Value::Builtin("GrayCode._at_rank") => objects::at_rank(ctx, arguments),
                _ => unreachable!("selected combinatorics constructor"),
            },
        },
    ],
    opaque_attributes: &[|expression, name| {
        if group_state::generators(expression).is_some()
            && let Some(operation) = crate::method_dispatch::operation(
                &format!("PermutationGroup.{name}")
            )
        {
            Some(crate::object::callable::bound(Value::Expr(expression.clone()), operation))
        } else {
            None
        }
    }],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { RUNTIME }
