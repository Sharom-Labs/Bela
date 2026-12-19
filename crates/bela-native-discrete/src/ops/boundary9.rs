//! Shared-table operations of `sympy.logic.algorithms.lra_theory` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::ClassSpec;
use crate::object::{attr, base, compare, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
use bela_core::Error;

/// `__init__(self, var, const, upper, equality, strict=None)`
pub static BOUNDARY_DUNDER_INIT: Op = Op::method(
    "Boundary.__init__",
    "sympy.logic.algorithms.lra_theory.Boundary.__init__",
    "Boundary",
    &[
        pos("self", Ty::Any),
        pos("var", Ty::Any),
        pos("const", Ty::Any),
        pos("upper", Ty::Any),
        pos("equality", Ty::Any),
        opt("strict", Ty::Any, Lit::None),
    ],
    Ty::Any,
    boundary_dunder_init,
)
.borrow_objects();

fn boundary_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let equality = a.value(4);
    if !boolean_member(c, &equality)? {
        assertion(boolean_member(c, &equality)?)?;
    }
    attr::set(c, &this, "var", a.value(1))?;
    let constant = a.value(2);
    let strict = a.value(5);
    if c.host.is_tuple(&constant)? {
        let s = c.host.rich_compare(
            "!=",
            &slot::get_item(c, &constant, &Value::int(1))?,
            &Value::int(0),
        )?;
        if c.truthy(&strict)? {
            assertion(c.truthy(&c.host.rich_compare("==", &s, &strict)?)?)?;
        }
        attr::set(
            c,
            &this,
            "bound",
            slot::get_item(c, &constant, &Value::int(0))?,
        )?;
        attr::set(c, &this, "strict", s)?;
    } else {
        attr::set(c, &this, "bound", constant)?;
        attr::set(c, &this, "strict", strict.clone())?;
    }
    let upper = if c.truthy(&equality)? {
        Value::None
    } else {
        a.value(3)
    };
    attr::set(c, &this, "upper", upper)?;
    attr::set(c, &this, "equality", equality)?;
    attr::set(c, &this, "strict", strict)?;
    assertion(
        !c.host
            .same_object(&attr::get(c, &this, "strict")?, &Value::None),
    )?;
    Ok(Value::None)
}

/// `from_upper(var)`
pub static BOUNDARY_FROM_UPPER: Op = Op::method(
    "Boundary.from_upper",
    "sympy.logic.algorithms.lra_theory.Boundary.from_upper",
    "Boundary",
    &[pos("var", Ty::Any)],
    Ty::Any,
    boundary_from_upper,
)
.staticmethod()
.borrow_objects();

fn boundary_from_upper(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    from_bound(c, &a.value(0), true)
}

/// `from_lower(var)`
pub static BOUNDARY_FROM_LOWER: Op = Op::method(
    "Boundary.from_lower",
    "sympy.logic.algorithms.lra_theory.Boundary.from_lower",
    "Boundary",
    &[pos("var", Ty::Any)],
    Ty::Any,
    boundary_from_lower,
)
.staticmethod()
.borrow_objects();

fn boundary_from_lower(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    from_bound(c, &a.value(0), false)
}

/// `get_negated(self)`
pub static BOUNDARY_GET_NEGATED: Op = Op::method(
    "Boundary.get_negated",
    "sympy.logic.algorithms.lra_theory.Boundary.get_negated",
    "Boundary",
    &[pos("self", Ty::Any)],
    Ty::Any,
    boundary_get_negated,
)
.borrow_objects();

fn boundary_get_negated(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = constructor(c)?;
    let this = a.value(0);
    let var = attr::get(c, &this, "var")?;
    let bound = attr::get(c, &this, "bound")?;
    let upper = Value::Bool(!c.truthy(&attr::get(c, &this, "upper")?)?);
    let equality = attr::get(c, &this, "equality")?;
    let strict = Value::Bool(!c.truthy(&attr::get(c, &this, "strict")?)?);
    base::construct(
        c,
        &constructor,
        vec![var, bound, upper, equality, strict],
        vec![],
    )
}

/// `get_inequality(self)`
pub static BOUNDARY_GET_INEQUALITY: Op = Op::method(
    "Boundary.get_inequality",
    "sympy.logic.algorithms.lra_theory.Boundary.get_inequality",
    "Boundary",
    &[pos("self", Ty::Any)],
    Ty::Any,
    boundary_get_inequality,
)
.borrow_objects();

fn boundary_get_inequality(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.truthy(&attr::get(c, &this, "equality")?)? {
        let eq = base::global_value(c, CLASS.module, "Eq", Value::Builtin("Eq"))?;
        let var = attr::get(c, &attr::get(c, &this, "var")?, "var")?;
        let bound = attr::get(c, &this, "bound")?;
        return if matches!(eq, Value::Builtin("Eq")) {
            relation(c, "==", &var, &bound)
        } else {
            c.host.call_object(&eq, vec![var, bound])
        };
    }
    let op = if c.truthy(&attr::get(c, &this, "upper")?)?
        && c.truthy(&attr::get(c, &this, "strict")?)?
    {
        "<"
    } else if !c.truthy(&attr::get(c, &this, "upper")?)?
        && c.truthy(&attr::get(c, &this, "strict")?)?
    {
        ">"
    } else if c.truthy(&attr::get(c, &this, "upper")?)? {
        "<="
    } else {
        ">="
    };
    let var = attr::get(c, &attr::get(c, &this, "var")?, "var")?;
    relation(c, op, &var, &attr::get(c, &this, "bound")?)
}

/// `__repr__(self)`
pub static BOUNDARY_DUNDER_REPR: Op = Op::method(
    "Boundary.__repr__",
    "sympy.logic.algorithms.lra_theory.Boundary.__repr__",
    "Boundary",
    &[pos("self", Ty::Any)],
    Ty::Any,
    boundary_dunder_repr,
)
.borrow_objects();

fn boundary_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let outer = base::global_value(c, CLASS.module, "repr", Value::Builtin("repr"))?;
    let inner = base::global_value(c, CLASS.module, "repr", Value::Builtin("repr"))?;
    let inequality = attr::call(c, &a.value(0), "get_inequality", vec![])?;
    let inner = repr_call(c, &inner, inequality)?;
    let text = concat(
        c,
        &concat(c, &Value::str("Boundary("), &inner)?,
        &Value::str(")"),
    )?;
    repr_call(c, &outer, text)
}

/// `__eq__(self, other)`
pub static BOUNDARY_DUNDER_EQ: Op = Op::method(
    "Boundary.__eq__",
    "sympy.logic.algorithms.lra_theory.Boundary.__eq__",
    "Boundary",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    boundary_dunder_eq,
)
.borrow_objects();

fn boundary_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = fields(c, &a.value(1))?;
    let this = fields(c, &a.value(0))?;
    Ok(Value::Bool(compare::equal(c, &this, &other)?))
}

/// `__hash__(self)`
pub static BOUNDARY_DUNDER_HASH: Op = Op::method(
    "Boundary.__hash__",
    "sympy.logic.algorithms.lra_theory.Boundary.__hash__",
    "Boundary",
    &[pos("self", Ty::Any)],
    Ty::Any,
    boundary_dunder_hash,
)
.borrow_objects();

fn boundary_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let hash = base::global_value(c, CLASS.module, "hash", Value::Builtin("hash"))?;
    let fields = fields(c, &a.value(0))?;
    if matches!(hash, Value::Builtin("hash")) {
        Ok(Value::int(crate::object::key::hash(&fields)?))
    } else {
        c.host.call_object(&hash, vec![fields])
    }
}

crate::register_ops! {
    BOUNDARY_DUNDER_INIT,
    BOUNDARY_FROM_UPPER,
    BOUNDARY_FROM_LOWER,
    BOUNDARY_GET_NEGATED,
    BOUNDARY_GET_INEQUALITY,
    BOUNDARY_DUNDER_REPR,
    BOUNDARY_DUNDER_EQ,
    BOUNDARY_DUNDER_HASH,
}

crate::register_classes! { CLASS, }
static CLASS: ClassSpec = ClassSpec {
    key: "sympy.logic.algorithms.lra_theory.Boundary",
    name: "Boundary",
    module: "sympy.logic.algorithms.lra_theory",
    properties: &[],
    methods: &[
        &BOUNDARY_DUNDER_INIT,
        &BOUNDARY_FROM_UPPER,
        &BOUNDARY_FROM_LOWER,
        &BOUNDARY_GET_NEGATED,
        &BOUNDARY_GET_INEQUALITY,
        &BOUNDARY_DUNDER_REPR,
        &BOUNDARY_DUNDER_EQ,
        &BOUNDARY_DUNDER_HASH,
    ],
};
fn assertion(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::Assertion(String::new()).into())
    }
}
fn boolean_member(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(compare::equal(c, &Value::Bool(true), v)? || compare::equal(c, &Value::Bool(false), v)?)
}
fn constructor(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        CLASS.module,
        "Boundary",
        Value::ClassIdentity(CLASS.identity()),
    )
}
fn from_bound(c: &Ctx<'_>, var: &Value, upper: bool) -> Result<Value> {
    let (direction, from_eq, bound) = if upper {
        ("upper_from_neg", "upper_from_eq", "upper")
    } else {
        ("lower_from_neg", "lower_from_eq", "lower")
    };
    let neg = if c.truthy(&attr::get(c, var, direction)?)? {
        -1
    } else {
        1
    };
    let class = constructor(c)?;
    let value = slot::get_item(c, &attr::get(c, var, bound)?, &Value::int(0))?;
    let equality = attr::get(c, var, from_eq)?;
    let strict = c.host.rich_compare(
        "!=",
        &slot::get_item(c, &attr::get(c, var, bound)?, &Value::int(1))?,
        &Value::int(0),
    )?;
    let mut b = base::construct(
        c,
        &class,
        vec![var.clone(), value, Value::Bool(upper), equality, strict],
        vec![],
    )?;
    if neg < 0 {
        b = attr::call(c, &b, "get_negated", vec![])?;
    }
    Ok(Value::Tuple(vec![b, Value::int(neg)]))
}
fn fields(c: &Ctx<'_>, obj: &Value) -> Result<Value> {
    ["var", "bound", "strict", "upper", "equality"]
        .iter()
        .map(|name| attr::get(c, obj, name))
        .collect::<Result<Vec<_>>>()
        .map(Value::Tuple)
}
fn relation(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && (op == "==" || matches!(a, Value::Expr(_)) || matches!(b, Value::Expr(_)))
    {
        use bela_core::Compound;
        let kind = match op {
            "==" => Compound::Equality,
            "<" => Compound::StrictLessThan,
            ">" => Compound::StrictGreaterThan,
            "<=" => Compound::LessThan,
            _ => Compound::GreaterThan,
        };
        let left = c.core.import(&c.sympify_expr(a)?)?;
        let right = c.core.import(&c.sympify_expr(b)?)?;
        return Ok(Value::Expr(c.core.relational(kind, &left, &right)?));
    }
    c.host.rich_compare(op, a, b)
}
fn repr_call(c: &Ctx<'_>, repr: &Value, value: Value) -> Result<Value> {
    if matches!(repr, Value::Builtin("repr")) {
        Ok(Value::str(&crate::object::repr::of(c, &value)?))
    } else {
        c.host.call_object(repr, vec![value])
    }
}
fn concat(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator("+", a, b)? {
        return Ok(value);
    }
    if let (Value::Str(a), Value::Str(b)) = (a, b) {
        return Ok(Value::str(&format!("{a}{b}")));
    }
    Err(Error::Type(format!(
        "can only concatenate str (not \"{}\") to str",
        c.host.type_name(b)
    ))
    .into())
}
