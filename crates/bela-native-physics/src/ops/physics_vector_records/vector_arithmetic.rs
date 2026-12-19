//! Vector arithmetic over ordinary scalar, matrix and frame protocols.
use super::{dyadic_products, dyadic_state, kinematics::item, vector_native};
use crate::object::{attr, base, iter, list};
use crate::op::{Op, Ty, pos};
use crate::{Arith, Ctx, MatrixHost, Result, Value, raw_ops};

pub(super) fn multiply_matrices(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return raw_ops::binary(c, Arith::Mul, a, b);
    }
    let product =
        bela_physics::mechanics::linearize::mul(c.core, &c.host.matrix(a)?, &c.host.matrix(b)?)?;
    c.host.matrix_classof(c.core, a, b, product)
}

fn class(c: &Ctx<'_>) -> Result<Value> {
    match c
        .host
        .native_class_object(&crate::ops::physics_vector_owner108::CLASS)?
    {
        Some(class) => Ok(class),
        None => Ok(Value::ClassIdentity(
            crate::ops::physics_vector_owner108::CLASS.identity(),
        )),
    }
}
fn make(c: &Ctx<'_>, args: Value) -> Result<Value> {
    base::construct(c, &class(c)?, vec![args], vec![])
}
fn singleton(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let s = base::global_value(c, "sympy", "S", Value::Builtin("S"))?;
    attr::get(c, &s, name)
}
pub fn arithmetic(c: &Ctx<'_>, this: &Value, op: &str, other: &Value) -> Result<Value> {
    let args = attr::get(c, this, "args")?;
    if op == "dot" && c.host.instance_of(other, &dyadic_state::class(c)?)? {
        return dyadic_products::vector(c, this, other, op);
    }
    match op {
        "add" => super::vector_add::add(
            c,
            this,
            other,
            Some(args),
            super::vector_add::Entry::SourceFrame,
        ),
        "sub" => {
            let negative = raw_ops::binary(c, Arith::Mul, other, &Value::int(-1))?;
            arithmetic(c, this, "add", &negative)
        }
        "mul" => {
            let scalar = c.sympify(other)?;
            if let Some(result) = vector_native::mul(c, this, &scalar)? {
                return Ok(result);
            }
            let out = list::new(Vec::new());
            let cursor = iter::of(c, &args)?;
            while let Some(pair) = c.host.next_object(&cursor)? {
                let column = raw_ops::binary(c, Arith::Mul, &scalar, &item(c, &pair, 0)?)?;
                list::append(&out, Value::Tuple(vec![column, item(c, &pair, 1)?]))?;
            }
            make(c, Value::Shared(out.object()))
        }
        "div" => {
            let inverse = raw_ops::true_divide(c, &singleton(c, "One")?, other)?;
            arithmetic(c, this, "mul", &inverse)
        }
        "dot" => {
            super::check_vector(c, other)?;
            let mut out = singleton(c, "Zero")?;
            if let Some(result) = vector_native::dot(c, this, other)? {
                out = result;
            } else {
                let left_cursor = iter::of(c, &args)?;
                while let Some(a) = c.host.next_object(&left_cursor)? {
                    let right_cursor = iter::of(c, &attr::get(c, other, "args")?)?;
                    while let Some(b) = c.host.next_object(&right_cursor)? {
                        let frame = item(c, &b, 1)?;
                        let dcm = attr::call(c, &frame, "dcm", vec![item(c, &a, 1)?])?;
                        let transpose = attr::get(c, &item(c, &b, 0)?, "T")?;
                        let term = multiply_matrices(c, &transpose, &dcm)?;
                        let term = multiply_matrices(c, &term, &item(c, &a, 0)?)?;
                        out = raw_ops::binary(c, Arith::Add, &out, &item(c, &term, 0)?)?;
                    }
                }
            }
            if c.truthy(&attr::get(c, &class(c)?, "simp")?)? {
                let trigsimp =
                    base::global_value(c, "sympy", "trigsimp", Value::Builtin("trigsimp"))?;
                out = base::construct(
                    c,
                    &trigsimp,
                    vec![out],
                    vec![("recursive".into(), Value::Bool(true))],
                )?;
            }
            Ok(out)
        }
        "eq" => {
            let other = if dyadic_state::eq_zero(c, other)? {
                make(c, Value::Shared(list::new(Vec::new()).object()))?
            } else {
                other.clone()
            };
            if super::check_vector(c, &other).is_err() {
                return Ok(Value::Bool(false));
            }
            let a = c.host.len_object(&args)?;
            let b = c.host.len_object(&attr::get(c, &other, "args")?)?;
            let same = if a == 0 || b == 0 {
                a == b
            } else {
                let frame = item(c, &item(c, &args, 0)?, 1)?;
                let difference = arithmetic(c, this, "sub", &other)?;
                let cursor = iter::of(c, &frame)?;
                let mut same = true;
                while let Some(axis) = c.host.next_object(&cursor)? {
                    let value = arithmetic(c, &difference, "dot", &axis)?;
                    let expanded = attr::call(c, &value, "expand", vec![])?;
                    if !c.truthy(&c.host.rich_compare("==", &expanded, &Value::int(0))?)? {
                        same = false;
                        break;
                    }
                }
                same
            };
            Ok(Value::Bool(same))
        }
        _ => unreachable!("private arithmetic selector"),
    }
}
macro_rules! binary {
    ($id:ident, $name:literal, $selector:literal) => {
        pub static $id: Op = Op::method(
            concat!("PhysicsVector.", $name),
            concat!("sympy.physics.vector.vector.Vector.", $name),
            "PhysicsVector",
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            Ty::Any,
            |c, a| arithmetic(c, &a.value(0), $selector, &a.value(1)),
        )
        .source_frame();
    };
}
binary!(RADD, "__radd__", "add");
binary!(SUB, "__sub__", "sub");
binary!(MUL, "__mul__", "mul");
binary!(DIV, "__truediv__", "div");
binary!(EQ, "__eq__", "eq");
binary!(DOT, "dot", "dot");
pub static NEG: Op = Op::method(
    "PhysicsVector.__neg__",
    "sympy.physics.vector.vector.Vector.__neg__",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| arithmetic(c, &a.value(0), "mul", &Value::int(-1)),
)
.source_frame();
pub static PRIVATE: Op = Op::function(
    "_slim_ph4_vector_arithmetic",
    "sympy_bela._sympy_bela._slim_ph4_vector_arithmetic",
    &[
        pos("self", Ty::Any),
        pos("op", Ty::Str),
        pos("other", Ty::Any),
    ],
    Ty::Any,
    |c, a| arithmetic(c, &a.value(0), &c.string(&a.value(1), "op")?, &a.value(2)),
)
.borrow_objects();
pub static RMUL: Op = Op::alias(
    &MUL,
    "PhysicsVector.__rmul__",
    "sympy.physics.vector.vector.Vector.__rmul__",
    "PhysicsVector",
);

pub static AND: Op = Op::alias(
    &DOT,
    "PhysicsVector.__and__",
    "sympy.physics.vector.vector.Vector.__and__",
    "PhysicsVector",
);
pub static RAND: Op = Op::alias(
    &DOT,
    "PhysicsVector.__rand__",
    "sympy.physics.vector.vector.Vector.__rand__",
    "PhysicsVector",
);
pub static RSUB: Op = Op::method(
    "PhysicsVector.__rsub__",
    "sympy.physics.vector.vector.Vector.__rsub__",
    "PhysicsVector",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| {
        let negative = raw_ops::negate(c, &a.value(0))?;
        arithmetic(c, &negative, "add", &a.value(1))
    },
)
.source_frame();

crate::register_ops! { RADD, SUB, MUL, RMUL, DIV, EQ, DOT, NEG, PRIVATE, AND, RAND, RSUB, }
