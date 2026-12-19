//! Source physics Vector construction and addition over live component owners.
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Property},
    dict, iter, list, slot,
};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
use bela_core::matrix_node as immutable;
const HOME: &str = "sympy.physics.vector.vector";

pub(crate) fn class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(c, HOME, "Vector", Value::ClassIdentity(CLASS.identity()))
}
pub(crate) fn is_zero(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    // Only the exact unexported native default is projected. Runtime and
    // subclass equality remains virtual, including its arbitrary return value.
    if !c.host.exports_containers()
        && let Some(state) = crate::object::instance::of(value)
        && std::ptr::eq(crate::object::instance::spec(&state)?, &CLASS)
    {
        return Ok(c.host.len_object(&attr::get(c, value, "args")?)? == 0);
    }
    c.truthy(&c.host.rich_compare("==", value, &Value::int(0))?)
}
fn zero_column(c: &Ctx<'_>) -> Result<Value> {
    let matrix = base::global_value(c, HOME, "Matrix", Value::Builtin("_physics_zero_column108"))?;
    if matches!(matrix, Value::Builtin("_physics_zero_column108")) {
        return Ok(Value::Expr(immutable::from_matrix(
            c.core,
            &bela_core::matrix_data::Matrix::zeros(c.core, 3, 1),
        )));
    }
    base::construct(
        c,
        &matrix,
        vec![Value::List(vec![
            Value::int(0),
            Value::int(0),
            Value::int(0),
        ])],
        vec![],
    )
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "args", Value::Shared(list::new(vec![]).object()))?;
    let mut input = a.value(1);
    if is_zero(c, &input)? {
        input = Value::Shared(list::new(vec![]).object());
    }
    let dict_class = if c.host.exports_containers() {
        // LOAD_GLOBAL reads the module dictionary, then builtins. Module
        // __getattr__ is not part of that lookup.
        let namespace = c.host.module_value(HOME, "__dict__", Value::None)?;
        let key = Value::str("dict");
        if slot::contains(c, &namespace, &key)? {
            slot::get_item(c, &namespace, &key)?
        } else {
            c.host
                .module_value("builtins", "dict", Value::Class("dict".into()))?
        }
    } else {
        Value::Class("dict".into())
    };
    let dictionary = if c.host.instance_of(&input, &dict_class)? {
        input
    } else {
        let d = Value::Shared(dict::new(dict::Flavor::Dict).object());
        let iterator = iter::of(c, &input)?;
        while let Some(term) = c.host.next_object(&iterator)? {
            let key = slot::get_item(c, &term, &Value::int(1))?;
            if slot::contains(c, &d, &key)? {
                let key = slot::get_item(c, &term, &Value::int(1))?;
                let old = slot::get_item(c, &d, &key)?;
                let next = slot::get_item(c, &term, &Value::int(0))?;
                let sum = if let Some(sum) = c.host.inplace_operator("+", &old, &next)? {
                    sum
                } else {
                    raw_ops::binary(c, Arith::Add, &old, &next)?
                };
                // The augmented assignment retains this evaluated key.
                slot::set_item(c, &d, key, sum)?;
            } else {
                let value = slot::get_item(c, &term, &Value::int(0))?;
                let key = slot::get_item(c, &term, &Value::int(1))?;
                slot::set_item(c, &d, key, value)?;
            }
        }
        d
    };
    let items = attr::call(c, &dictionary, "items", vec![])?;
    let iterator = iter::of(c, &items)?;
    while let Some(item) = c.host.next_object(&iterator)? {
        let pair = iter::items(c, &item)?;
        if pair.len() != 2 {
            return Err(
                Error::InvalidArgument("dictionary item must contain two values".into()).into(),
            );
        }
        let zero = zero_column(c)?;
        if c.truthy(&c.host.rich_compare("!=", &pair[1], &zero)?)? {
            let args = attr::get(c, &this, "args")?;
            attr::call(
                c,
                &args,
                "append",
                vec![Value::Tuple(vec![pair[1].clone(), pair[0].clone()])],
            )?;
        }
    }
    Ok(Value::None)
}
fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    crate::ops::physics_vector_records::vector_add::add(
        c,
        &a.value(0),
        &a.value(1),
        None,
        crate::ops::physics_vector_records::vector_add::Entry::Installed,
    )
}

pub static INIT: Op = Op::method(
    "PhysicsVector.__init__",
    "sympy.physics.vector.vector.Vector.__init__",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("inlist", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();
pub static ADD: Op = Op::method(
    "PhysicsVector.__add__",
    "sympy.physics.vector.vector.Vector.__add__",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    add,
)
.borrow_objects();
fn string(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host.exports_containers() {
        // Printable.__str__ delegates to the actual StrPrinter and its live
        // _sympystr override. Keep the caller's printer settings and hooks.
        let printer = base::global_value(c, "sympy.printing.str", "sstr", Value::None)?;
        return base::construct(c, &printer, vec![this], vec![("order".into(), Value::None)]);
    }
    let arguments = attr::get(c, &this, "args")?;
    let mut terms = iter::items(c, &arguments)?;
    if terms.is_empty() {
        return Ok(Value::str("0"));
    }
    if terms.len() > 1 {
        let mapping = dict::new(dict::Flavor::Dict);
        for term in &terms {
            let frame = slot::get_item(c, term, &Value::int(1))?;
            let column = slot::get_item(c, term, &Value::int(0))?;
            dict::set_item(c, &mapping, frame, column)?;
        }
        let mut frames = dict::items(c, &mapping)?
            .into_iter()
            .map(|(key, _)| key)
            .collect::<Vec<_>>();
        let key = crate::object::attrgetter::attrgetter_value(vec!["index".into()]);
        crate::object::sort::sort_items(c, &mut frames, Some(&key), false)?;
        terms = frames
            .into_iter()
            .map(|frame| {
                Ok(Value::Tuple(vec![
                    dict::get_item(c, &mapping, &frame)?,
                    frame,
                ]))
            })
            .collect::<Result<_>>()?;
    }
    let mut output = String::new();
    for term in terms {
        let column = slot::get_item(c, &term, &Value::int(0))?;
        let frame = slot::get_item(c, &term, &Value::int(1))?;
        for index in 0..3 {
            let coefficient = slot::get_item(c, &column, &Value::int(index))?;
            let one = c.truthy(&c.host.rich_compare("==", &coefficient, &Value::int(1))?)?;
            let negative_one =
                !one && c.truthy(&c.host.rich_compare("==", &coefficient, &Value::int(-1))?)?;
            if one || negative_one {
                let names = attr::get(c, &frame, "str_vecs")?;
                let name = slot::get_item(c, &names, &Value::int(index))?;
                output.push_str(if one { " + " } else { " - " });
                output.push_str(&c.string(&name, "basis vector name")?);
            } else if c.truthy(&c.host.rich_compare("!=", &coefficient, &Value::int(0))?)? {
                let mut text = c.host.format_object(&coefficient)?;
                if c.host
                    .basic_expr(&coefficient)?
                    .is_some_and(|e| matches!(e.node(), bela_core::Node::Add(_)))
                {
                    text = format!("({text})");
                }
                if text.is_empty() {
                    return Err(Error::Index("string index out of range".into()).into());
                }
                let negative = text.starts_with('-');
                if negative {
                    text.remove(0);
                }
                let names = attr::get(c, &frame, "str_vecs")?;
                let name = slot::get_item(c, &names, &Value::int(index))?;
                output.push_str(if negative { " - " } else { " + " });
                output.push_str(&text);
                output.push('*');
                output.push_str(&c.string(&name, "basis vector name")?);
            }
        }
    }
    let output = output
        .strip_prefix(" + ")
        .or_else(|| output.strip_prefix(' '))
        .unwrap_or(&output);
    Ok(Value::str(output))
}
pub static STR: Op = Op::method(
    "PhysicsVector.__str__",
    "sympy.physics.vector.vector.Vector.__str__",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    string,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "PhysicsVector.__repr__",
    "sympy.physics.vector.vector.Vector.__repr__",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    string,
)
.borrow_objects();
pub static HASH: Op = Op::method(
    "PhysicsVector.__hash__",
    "sympy.physics.vector.vector.Vector.__hash__",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let args = attr::get(c, &a.value(0), "args")?;
        let tuple = Value::Tuple(iter::items(c, &args)?);
        Ok(Value::int(c.host.hash_value(&tuple)?))
    },
)
.source_frame();
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.vector.vector.Vector",
    name: "Vector",
    module: HOME,
    properties: &[Property {
        name: "func",
        get: |c, _| class(c),
        set: None,
    }],
    methods: &[
        &INIT,
        &ADD,
        &STR,
        &REPR,
        &HASH,
        &super::physics_vector_magnitude69::MAGNITUDE,
        &super::vector_queries55::FREE_SYMBOLS,
        &super::vector_queries55::FREE_DYNAMICSYMBOLS,
        &super::vector_scalar53::ANGLE,
        &super::physics_vector_records::vector_functions::VECTOR_EXPRESS,
        &super::physics_vector_records::vector_functions::VECTOR_DT,
        &super::physics_vector_records::vector_functions::VECTOR_DIFF,
        &crate::ops::physics_vector_records::vector_arithmetic::RADD,
        &crate::ops::physics_vector_records::vector_arithmetic::SUB,
        &crate::ops::physics_vector_records::vector_arithmetic::RSUB,
        &crate::ops::physics_vector_records::vector_arithmetic::MUL,
        &crate::ops::physics_vector_records::vector_arithmetic::RMUL,
        &crate::ops::physics_vector_records::vector_arithmetic::DIV,
        &crate::ops::physics_vector_records::vector_arithmetic::EQ,
        &crate::ops::physics_vector_records::vector_arithmetic::DOT,
        &crate::ops::physics_vector_records::vector_arithmetic::AND,
        &crate::ops::physics_vector_records::vector_arithmetic::RAND,
        &crate::ops::physics_vector_records::vector_arithmetic::NEG,
        &crate::ops::physics_vector_records::vector_extra::NORMALIZE,
        &crate::ops::physics_vector_records::vector_extra::MATRIX,
        &crate::ops::physics_vector_records::vector_extra::CROSS,
        &crate::ops::physics_vector_records::vector_extra::XOR,
        &crate::ops::physics_vector_records::vector_extra::EVAL,
        &crate::ops::physics_vector_records::vector_transform::APPLY,
        &crate::ops::physics_vector_records::vector_transform::DOIT,
        &crate::ops::physics_vector_records::vector_transform::SIMPLIFY,
        &crate::ops::physics_vector_records::vector_transform::SUBS,
        &crate::ops::physics_vector_records::vector_transform::XREPLACE,
        &crate::ops::physics_vector_records::vector_transform::SEPARATE,
        &crate::ops::physics_vector_records::vector_format::STR,
        &crate::ops::physics_vector_records::vector_format::LATEX,
        &crate::ops::physics_vector_records::vector_format::PRETTY,
        &crate::ops::physics_vector_records::dyadic_products::OUTER,
        &crate::ops::physics_vector_records::dyadic_products::OR,
    ],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("simp", || Value::Bool(false)),
        ("is_number", || Value::Bool(false)),
    ],
};
crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
// Printable slots are native owner vtable entries, not Vector-owned public
// operations: the Python source inherits them from Printable.
crate::register_ops! { INIT, ADD, HASH, }
