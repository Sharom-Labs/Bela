//! Token field lookup and constructor policy, including opaque user tokens.
use crate::{Ctx, Result, Value};
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use bela_codegen::{legacy, types, codegen_class, CodegenClass};
use bela_core::{Node, Error};
use super::slim_vc1_codegen_printing::{Codec, NativeCodec};
use super::codegen_ast_tier2::arguments::{argument, NativeEnv};

pub fn getfield_with(c: &Ctx<'_>, object: &Value, name: &str, codec: &dyn Codec) -> Result<Value> {
    let expression = c.convert(object)?; let mut class_name = None;
    if let Some(class) = codegen_class(&expression) {
        if class.is_string() && name == "text" { return Ok(Value::str(types::text(&expression).unwrap_or(""))); }
        if let Some(value) = types::field(&expression, name) { return Ok(Value::Expr(value.clone())); }
    } else if let Node::Opaque(_, args) = expression.node() {
        let (class, name_of_class) = codec.class(c, object)?; class_name = Some(name_of_class);
        let fields = codec.strings(c, &attr::get(c, &class, "_fields")?)?;
        let hidden = codec.strings(c, &attr::get(c, &class, "not_in_args")?)?;
        if let Some((index, hidden)) = legacy::user_field_index(&fields, &hidden, name) {
            if let Some(value) = args.get(index) {
                if hidden { if let Node::Str(text) = value.node() { return Ok(Value::str(text)); } }
                else { return Ok(Value::Expr(value.clone())); }
            }
        }
    }
    let class_name = match class_name { Some(name) => name, None => codec.class(c, object)?.1 };
    Err(Error::Attribute(format!("'{class_name}' object has no attribute '{name}'")).into())
}
pub static GETFIELD: Op = Op::function("_slim_vc1_codegen_getfield", "sympy_bela._runtime._slim_vc1_codegen_getfield", &[pos("object", Ty::Any), pos("name", Ty::Str)], Ty::Any,
    |c, a| getfield_with(c, &a.value(0), &c.string(&a.value(1), "name")?, &NativeCodec)).borrow_objects();
pub static CONSTRUCT_FIELD: Op = Op::function("_slim_vc1_codegen_construct_field", "sympy_bela._runtime._slim_vc1_codegen_construct_field",
    &[pos("class_index", Ty::Int), pos("field_index", Ty::Int), pos("value", Ty::Any)], Ty::Any, |c, a| {
        let class = usize::try_from(c.index(&a.value(0), "class_index")?).ok().and_then(|index| CodegenClass::ALL.get(index)).copied().ok_or_else(|| Error::InvalidArgument("unknown codegen class index".into()))?;
        let index = usize::try_from(c.index(&a.value(1), "field_index")?).map_err(|_| Error::InvalidArgument("unknown codegen field index".into()))?;
        let arg = argument(c, &a.value(2))?; let env = NativeEnv::new(c);
        match legacy::construct_field(c.core, class, index, arg, &env)? {
            legacy::FieldConstruction::Text(value) => value.map(|value| Value::str(&value)).map_err(Into::into),
            legacy::FieldConstruction::Expr(result) => env.finish(result),
        }
    }).borrow_objects();
crate::register_ops! { GETFIELD, CONSTRUCT_FIELD }
