//! The source `__lt__` of tensor index types, indices and heads as table
//! methods (contract A6.8, G25 proof): natively an engine value finds them
//! through A6.4, so `sorted` of tensor indices compares as SymPy does.
//! Tuple and list comparisons go through `object::sort::rich_less`, which
//! returns the first unequal pair's own `<` result as CPython's tuple
//! comparison does.
use crate::object::{attr, sort};
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};

macro_rules! lt {
    ($id:ident, $class:literal, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".__lt__"),
            concat!("sympy.tensor.tensor.", $class, ".__lt__"),
            $class,
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

lt!(TENSOR_INDEX_TYPE_LT, "TensorIndexType", index_type_lt);
lt!(TENSOR_INDEX_LT, "TensorIndex", index_lt);
lt!(TENSOR_HEAD_LT, "TensorHead", head_lt);

crate::register_ops! { TENSOR_INDEX_TYPE_LT, TENSOR_INDEX_LT, TENSOR_HEAD_LT, }

/// `self.name < other.name`
fn index_type_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = attr::get(c, &a.value(0), "name")?;
    let y = attr::get(c, &a.value(1), "name")?;
    sort::rich_less(c, &x, &y)
}

/// `(self.tensor_index_type, self.name) < (other.tensor_index_type, other.name)`
fn index_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pair = |v: &Value| -> Result<Value> {
        Ok(Value::Tuple(vec![
            attr::get(c, v, "tensor_index_type")?,
            attr::get(c, v, "name")?,
        ]))
    };
    sort::rich_less(c, &pair(&a.value(0))?, &pair(&a.value(1))?)
}

/// `(self.name, self.index_types) < (other.name, other.index_types)`
fn head_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let pair = |v: &Value| -> Result<Value> {
        Ok(Value::Tuple(vec![
            attr::get(c, v, "name")?,
            attr::get(c, v, "index_types")?,
        ]))
    };
    sort::rich_less(c, &pair(&a.value(0))?, &pair(&a.value(1))?)
}

/// `TensorHead.name`, which `TensorHead.__lt__` reads natively.
static HEAD_NAME: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "TensorHead",
    attrs: &[("name", |c, v| {
        super::tensor_value_attrs9::name_field(c, v, 0)
    })],
};
crate::register_value_attrs! { HEAD_NAME, }
