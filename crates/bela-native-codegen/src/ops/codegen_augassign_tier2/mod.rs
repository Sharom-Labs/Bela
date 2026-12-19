//! Augmented-assignment convenience dispatch through the checked AST constructors.
use crate::object::{base, key, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_codegen::CodegenClass;
use bela_core::Error;

pub static AUG_ASSIGN: Op = Op::function(
    "aug_assign",
    "sympy.codegen.ast.aug_assign",
    &[pos("lhs", Ty::Any), pos("op", Ty::Any), pos("rhs", Ty::Any)],
    Ty::Any,
    aug_assign,
)
.borrow_objects();

fn aug_assign(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let operator = a.value(1);
    let invalid = || -> Result<Value> {
        Err(Error::InvalidArgument(format!(
            "Unrecognized operator {}",
            c.host.to_str(&operator)?
        ))
        .into())
    };
    if c.host.exports_containers() {
        // SymPy reads this live dictionary twice (membership, then indexing).
        // Preserve custom key protocols, constructor rebinding and identity.
        let classes = base::global_value(c, "sympy.codegen.ast", "augassign_classes", Value::None)?;
        if !slot::contains(c, &classes, &operator)? {
            return invalid();
        }
        let constructor = slot::get_item(c, &classes, &operator)?;
        return c
            .host
            .call_kw_preserving(&constructor, vec![a.value(0), a.value(2)], vec![]);
    }
    // A runtime-less dictionary still rejects unhashable operator keys first.
    key::hash(&operator).map_err(|error| c.host.dictionary_key_error(&operator, error))?;
    let Some(class) = c
        .string_value(&operator)
        .as_deref()
        .and_then(CodegenClass::from_binop)
    else {
        return invalid();
    };
    c.host.call_kw_preserving(
        &Value::Builtin("_codegen_new"),
        vec![
            Value::str(class.name()),
            Value::List(vec![a.value(0), a.value(2)]),
        ],
        vec![],
    )
}

crate::register_ops! { AUG_ASSIGN, }
