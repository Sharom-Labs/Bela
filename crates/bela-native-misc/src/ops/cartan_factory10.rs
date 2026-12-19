//! The source Cartan factory, constructing ordinary general Cartan instances.
use crate::object::{
    base,
    class::{ClassSpec, Layout, Shape},
    compare, slot,
};
use crate::{
    Args, Ctx, Op, Result, Ty, Value,
    op::{pos, varargs},
};
use bela_core::Error;

pub static CARTANTYPE_GENERATOR_DUNDER_CALL: Op = Op::method(
    "CartanType_generator.__call__",
    "sympy.liealgebras.cartan_type.CartanType_generator.__call__",
    "CartanType_generator",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a: &Args| {
        let input = a
            .varargs
            .first()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        generate(c, input)
    },
)
.borrow_objects();

pub fn generate(c: &Ctx<'_>, input: &Value) -> Result<Value> {
    let (letter, n) = if matches!(input, Value::List(_))
        || crate::object::list::of(input).is_some()
        || c.host
            .instance_of(input, &Value::Class("builtins.list".into()))?
    {
        let letter = slot::get_item(c, input, &Value::int(0))?;
        let integer = base::global_value(c, CLASS.module, "int", Value::Builtin("int"))?;
        let rank = slot::get_item(c, input, &Value::int(1))?;
        (letter, convert_rank(c, &integer, rank)?)
    } else if matches!(input, Value::Str(_))
        || c.host
            .instance_of(input, &Value::Class("builtins.str".into()))?
    {
        let letter = slot::get_item(c, input, &Value::int(0))?;
        let integer = base::global_value(c, CLASS.module, "int", Value::Builtin("int"))?;
        let slice = Value::Slice(std::sync::Arc::new(crate::slice::Slice {
            start: Value::int(1),
            stop: Value::None,
            step: Value::None,
            original: None,
        }));
        let tail = slot::get_item(c, input, &slice)?;
        (letter, convert_rank(c, &integer, tail)?)
    } else {
        return Err(Error::Type(
            "Argument must be a string (e.g. 'A3') or a list (e.g. ['A', 3])".into(),
        )
        .into());
    };
    if c.host.compare("<", &n, &Value::int(0))? {
        return Err(Error::InvalidArgument("Lie algebra rank cannot be negative".into()).into());
    }
    for (letter_name, module, name, spec) in [
        (
            "A",
            "sympy.liealgebras.type_a",
            "TypeA",
            &super::cartan_objects9::TYPE_A,
        ),
        (
            "B",
            "sympy.liealgebras.type_b",
            "TypeB",
            &super::cartan_objects9::TYPE_B,
        ),
        (
            "C",
            "sympy.liealgebras.type_c",
            "TypeC",
            &super::cartan_objects9::TYPE_C,
        ),
        (
            "D",
            "sympy.liealgebras.type_d",
            "TypeD",
            &super::cartan_objects9::TYPE_D,
        ),
        (
            "E",
            "sympy.liealgebras.type_e",
            "TypeE",
            &super::cartan_objects9::TYPE_E,
        ),
        (
            "F",
            "sympy.liealgebras.type_f",
            "TypeF",
            &super::cartan_objects9::TYPE_F,
        ),
        (
            "G",
            "sympy.liealgebras.type_g",
            "TypeG",
            &super::cartan_objects9::TYPE_G,
        ),
    ] {
        if !compare::equal(c, &letter, &Value::str(letter_name))? {
            continue;
        }
        let valid = match letter_name {
            "E" => {
                c.host.compare(">=", &n, &Value::int(6))?
                    && c.host.compare("<=", &n, &Value::int(8))?
            }
            "F" => c.truthy(&c.host.rich_compare("==", &n, &Value::int(4))?)?,
            "G" => c.truthy(&c.host.rich_compare("==", &n, &Value::int(2))?)?,
            _ => true,
        };
        if valid {
            let class = base::global_value(c, module, name, Value::ClassIdentity(spec.identity()))?;
            return c.host.call_kw_preserving(&class, vec![n], vec![]);
        }
    }
    Ok(Value::None)
}

fn convert_rank(c: &Ctx<'_>, integer: &Value, rank: Value) -> Result<Value> {
    if matches!(integer, Value::Builtin("int")) {
        Ok(Value::Int(c.host.int(&rank)?))
    } else {
        c.host.call_kw_preserving(integer, vec![rank], vec![])
    }
}

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.liealgebras.cartan_type.CartanType_generator",
    name: "CartanType_generator",
    module: "sympy.liealgebras.cartan_type",
    properties: &[],
    methods: &[&CARTANTYPE_GENERATOR_DUNDER_CALL],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::Dict,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_ops! { CARTANTYPE_GENERATOR_DUNDER_CALL, }
