//! Shared-table operations of `sympy.polys.orderings` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
    instance, iter,
};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
pub const MODULE: &str = "sympy.polys.orderings";

/// `__repr__(self)`
pub static MONOMIALORDER_DUNDER_REPR: Op = Op::method(
    "MonomialOrder.__repr__",
    "sympy.polys.orderings.MonomialOrder.__repr__",
    "MonomialOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomialorder_dunder_repr,
)
.borrow_objects();

pub fn monomialorder_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Str(
        format!("{}()", class_name(c, &a.value(0))?).into(),
    ))
}

/// `__str__(self)`
pub static MONOMIALORDER_DUNDER_STR: Op = Op::method(
    "MonomialOrder.__str__",
    "sympy.polys.orderings.MonomialOrder.__str__",
    "MonomialOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomialorder_dunder_str,
)
.borrow_objects();

pub fn monomialorder_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::get(c, &a.value(0), "alias")
}

/// `__call__(self, monomial)`
pub static MONOMIALORDER_DUNDER_CALL: Op = Op::method(
    "MonomialOrder.__call__",
    "sympy.polys.orderings.MonomialOrder.__call__",
    "MonomialOrder",
    &[pos("self", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    monomialorder_dunder_call,
)
.borrow_objects();

pub fn monomialorder_dunder_call(_c: &Ctx<'_>, _a: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}

/// `__eq__(self, other)`
pub static MONOMIALORDER_DUNDER_EQ: Op = Op::method(
    "MonomialOrder.__eq__",
    "sympy.polys.orderings.MonomialOrder.__eq__",
    "MonomialOrder",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomialorder_dunder_eq,
)
.borrow_objects();

pub fn monomialorder_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    crate::object::compare::rich_equal(
        c,
        &attr::get(c, &a.value(0), "__class__")?,
        &attr::get(c, &a.value(1), "__class__")?,
    )
}

/// `__hash__(self)`
pub static MONOMIALORDER_DUNDER_HASH: Op = Op::method(
    "MonomialOrder.__hash__",
    "sympy.polys.orderings.MonomialOrder.__hash__",
    "MonomialOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomialorder_dunder_hash,
)
.borrow_objects()
.with_object_program(&ORDER_HASH_PROGRAM);

static ORDER_HASH_PROGRAM: crate::object::program::Program = {
    use crate::object::program::{Expr as E, Program, Statement as S};
    Program {
        native_body: None,
        runtime_owner: None,
        parameters: 1,
        locals: 1,
        body: &[
            // Preserve the installed class lookup before selecting hash.
            S::Assign(0, E::Attribute(&E::Argument(0), "__class__")),
            S::Return(E::Call(&E::Global(MODULE, "hash", "hash"), &[E::Local(0)])),
        ],
    }
};
pub fn monomialorder_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    ORDER_HASH_PROGRAM.run(c, &[a.value(0)])
}

/// `__ne__(self, other)`
pub static MONOMIALORDER_DUNDER_NE: Op = Op::method(
    "MonomialOrder.__ne__",
    "sympy.polys.orderings.MonomialOrder.__ne__",
    "MonomialOrder",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomialorder_dunder_ne,
)
.borrow_objects();

pub fn monomialorder_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(!c.host.truthy(
        &crate::object::compare::rich_equal(c, &a.value(0), &a.value(1))?,
    )?))
}

crate::register_ops! {
    MONOMIALORDER_DUNDER_REPR,
    MONOMIALORDER_DUNDER_STR,
    MONOMIALORDER_DUNDER_CALL,
    MONOMIALORDER_DUNDER_EQ,
    MONOMIALORDER_DUNDER_HASH,
    MONOMIALORDER_DUNDER_NE,
    LEXORDER_DUNDER_CALL,
    GRADEDLEXORDER_DUNDER_CALL,
    REVERSEDGRADEDLEXORDER_DUNDER_CALL,
    PRODUCTORDER_DUNDER_INIT,
    PRODUCTORDER_DUNDER_CALL,
    PRODUCTORDER_DUNDER_REPR,
    PRODUCTORDER_DUNDER_STR,
    PRODUCTORDER_DUNDER_EQ,
    PRODUCTORDER_DUNDER_HASH,
    INVERSEORDER_DUNDER_INIT,
    INVERSEORDER_DUNDER_STR,
    INVERSEORDER_DUNDER_CALL,
    INVERSEORDER_DUNDER_EQ,
    INVERSEORDER_DUNDER_HASH,
    MONOMIAL_KEY,
    BUILD_PRODUCT_ORDER,
    GENS_KEY,
}

/// `__call__(self, monomial)`
pub static LEXORDER_DUNDER_CALL: Op = Op::method(
    "LexOrder.__call__",
    "sympy.polys.orderings.LexOrder.__call__",
    "LexOrder",
    &[pos("self", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    lexorder_dunder_call,
)
.borrow_objects();

pub fn lexorder_dunder_call(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(a.value(1))
}

/// `__call__(self, monomial)`
pub static GRADEDLEXORDER_DUNDER_CALL: Op = Op::method(
    "GradedLexOrder.__call__",
    "sympy.polys.orderings.GradedLexOrder.__call__",
    "GradedLexOrder",
    &[pos("self", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    gradedlexorder_dunder_call,
)
.borrow_objects();

pub fn gradedlexorder_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Tuple(vec![total(c, &a.value(1))?, a.value(1)]))
}

/// `__call__(self, monomial)`
pub static REVERSEDGRADEDLEXORDER_DUNDER_CALL: Op = Op::method(
    "ReversedGradedLexOrder.__call__",
    "sympy.polys.orderings.ReversedGradedLexOrder.__call__",
    "ReversedGradedLexOrder",
    &[pos("self", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    reversedgradedlexorder_dunder_call,
)
.borrow_objects();

pub fn reversedgradedlexorder_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let sum = total(c, &a.value(1))?;
    let mut reverse = Vec::new();
    for item in iter::items(c, &a.value(1))? {
        reverse.push(crate::raw_ops::negate(c, &item)?);
    }
    reverse.reverse();
    Ok(Value::Tuple(vec![sum, Value::Tuple(reverse)]))
}

/// `__init__(self, *args)`
pub static PRODUCTORDER_DUNDER_INIT: Op = Op::method(
    "ProductOrder.__init__",
    "sympy.polys.orderings.ProductOrder.__init__",
    "ProductOrder",
    &[pos("self", Ty::Any), varargs("args", Ty::Expr)],
    Ty::Any,
    productorder_dunder_init,
)
.borrow_objects();

pub fn productorder_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(c, &a.value(0), "args", Value::Tuple(a.varargs.clone()))?;
    Ok(Value::None)
}

/// `__call__(self, monomial)`
pub static PRODUCTORDER_DUNDER_CALL: Op = Op::method(
    "ProductOrder.__call__",
    "sympy.polys.orderings.ProductOrder.__call__",
    "ProductOrder",
    &[pos("self", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    productorder_dunder_call,
)
.borrow_objects();

pub fn productorder_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let args = attr::get(c, &a.value(0), "args")?;
    let iterator = iter::of(c, &args)?;
    let mut keys = Vec::new();
    while let Some(pair) = c.host.next_object(&iterator)? {
        let pair = unpack(c, &pair)?;
        let selection = base::construct(c, &pair[1], vec![a.value(1)], vec![])?;
        keys.push(base::construct(c, &pair[0], vec![selection], vec![])?);
    }
    Ok(Value::Tuple(keys))
}

/// `__repr__(self)`
pub static PRODUCTORDER_DUNDER_REPR: Op = Op::method(
    "ProductOrder.__repr__",
    "sympy.polys.orderings.ProductOrder.__repr__",
    "ProductOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    productorder_dunder_repr,
)
.borrow_objects();

pub fn productorder_dunder_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    product_print(c, &a.value(0), true)
}

/// `__str__(self)`
pub static PRODUCTORDER_DUNDER_STR: Op = Op::method(
    "ProductOrder.__str__",
    "sympy.polys.orderings.ProductOrder.__str__",
    "ProductOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    productorder_dunder_str,
)
.borrow_objects();

pub fn productorder_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    product_print(c, &a.value(0), false)
}

/// `__eq__(self, other)`
pub static PRODUCTORDER_DUNDER_EQ: Op = Op::method(
    "ProductOrder.__eq__",
    "sympy.polys.orderings.ProductOrder.__eq__",
    "ProductOrder",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    productorder_dunder_eq,
)
.borrow_objects();

pub fn productorder_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    if !is_instance(c, &other, "ProductOrder", &PRODUCT_CLASS)? {
        return Ok(Value::Bool(false));
    }
    crate::object::compare::rich_equal(
        c,
        &attr::get(c, &a.value(0), "args")?,
        &attr::get(c, &other, "args")?,
    )
}

/// `__hash__(self)`
pub static PRODUCTORDER_DUNDER_HASH: Op = Op::method(
    "ProductOrder.__hash__",
    "sympy.polys.orderings.ProductOrder.__hash__",
    "ProductOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    productorder_dunder_hash,
)
.borrow_objects();

pub fn productorder_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    hash(
        c,
        Value::Tuple(vec![
            attr::get(c, &a.value(0), "__class__")?,
            attr::get(c, &a.value(0), "args")?,
        ]),
    )
}

/// `__init__(self, O)`
pub static INVERSEORDER_DUNDER_INIT: Op = Op::method(
    "InverseOrder.__init__",
    "sympy.polys.orderings.InverseOrder.__init__",
    "InverseOrder",
    &[pos("self", Ty::Any), pos("O", Ty::Any)],
    Ty::Any,
    inverseorder_dunder_init,
)
.borrow_objects();

pub fn inverseorder_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(c, &a.value(0), "O", a.value(1))?;
    Ok(Value::None)
}

/// `__str__(self)`
pub static INVERSEORDER_DUNDER_STR: Op = Op::method(
    "InverseOrder.__str__",
    "sympy.polys.orderings.InverseOrder.__str__",
    "InverseOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    inverseorder_dunder_str,
)
.borrow_objects();

pub fn inverseorder_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Str(
        format!("i{}", text(c, "str", attr::get(c, &a.value(0), "O")?)?).into(),
    ))
}

/// `__call__(self, monomial)`
pub static INVERSEORDER_DUNDER_CALL: Op = Op::method(
    "InverseOrder.__call__",
    "sympy.polys.orderings.InverseOrder.__call__",
    "InverseOrder",
    &[pos("self", Ty::Any), pos("monomial", Ty::Any)],
    Ty::Any,
    inverseorder_dunder_call,
)
.borrow_objects();

pub fn inverseorder_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let order = attr::get(c, &a.value(0), "O")?;
    let key = base::construct(c, &order, vec![a.value(1)], vec![])?;
    inverse_key(c, &key, 0)
}

/// `__eq__(self, other)`
pub static INVERSEORDER_DUNDER_EQ: Op = Op::method(
    "InverseOrder.__eq__",
    "sympy.polys.orderings.InverseOrder.__eq__",
    "InverseOrder",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    inverseorder_dunder_eq,
)
.borrow_objects();

pub fn inverseorder_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    if !is_instance(c, &other, "InverseOrder", &INVERSE_CLASS)? {
        return Ok(Value::Bool(false));
    }
    crate::object::compare::rich_equal(
        c,
        &attr::get(c, &other, "O")?,
        &attr::get(c, &a.value(0), "O")?,
    )
}

/// `__hash__(self)`
pub static INVERSEORDER_DUNDER_HASH: Op = Op::method(
    "InverseOrder.__hash__",
    "sympy.polys.orderings.InverseOrder.__hash__",
    "InverseOrder",
    &[pos("self", Ty::Any)],
    Ty::Any,
    inverseorder_dunder_hash,
)
.borrow_objects();

pub fn inverseorder_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    hash(
        c,
        Value::Tuple(vec![
            attr::get(c, &a.value(0), "__class__")?,
            attr::get(c, &a.value(0), "O")?,
        ]),
    )
}

/// `monomial_key(order=None, gens=None)`
pub static MONOMIAL_KEY: Op = Op::function(
    "monomial_key",
    "sympy.polys.orderings.monomial_key",
    &[
        opt("order", Ty::Any, Lit::None),
        opt("gens", Ty::Any, Lit::None),
    ],
    Ty::Any,
    monomial_key,
)
.borrow_objects();

pub fn monomial_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    key_function(c, a.value(0), a.value(1))
}

/// `build_product_order(arg, gens)`
pub static BUILD_PRODUCT_ORDER: Op = Op::function(
    "build_product_order",
    "sympy.polys.orderings.build_product_order",
    &[pos("arg", Ty::Any), pos("gens", Ty::Any)],
    Ty::Any,
    build_product_order,
)
.borrow_objects();

pub fn build_product_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    build_product(c, a.value(0), a.value(1))
}

pub fn class_name(c: &Ctx<'_>, object: &Value) -> Result<String> {
    c.host.to_str(&attr::get(
        c,
        &attr::get(c, object, "__class__")?,
        "__name__",
    )?)
}
pub fn text(c: &Ctx<'_>, name: &'static str, value: Value) -> Result<String> {
    let function = base::global_value(c, MODULE, name, Value::Builtin(name))?;
    if matches!(function,Value::Builtin(actual) if actual==name) {
        if name == "repr" {
            c.host.repr(&value)
        } else if let Some(result) = source_str_slot(c, &value)? {
            crate::object::repr::string_result(c, &value, &result, "__str__")
        } else {
            c.host.to_str(&value)
        }
    } else {
        let result = base::construct(c, &function, vec![value], vec![])?;
        // str/repr already produced the text; a str subclass must not have
        // its own __str__ called a second time merely to encode its contents.
        if let Some(text) = c.string_value(&result) {
            Ok(text)
        } else {
            c.host.to_str(&result)
        }
    }
}
pub fn source_str_slot(c: &Ctx<'_>, value: &Value) -> Result<Option<Value>> {
    if let Some(state) = instance::of(value)
        && let Some(op) = crate::object::class::find_method(instance::spec(&state)?, "__str__")
    {
        return attr::invoke(c, op, value.clone(), vec![]).map(Some);
    }
    Ok(None)
}
pub fn hash(c: &Ctx<'_>, value: Value) -> Result<Value> {
    builtin_call(c, "hash", vec![value.clone()], vec![], |c, _| {
        (if c.host.exports_containers() {
            c.host.hash_value(&value)
        } else {
            crate::object::key::hash(&value)
        })
        .map(Value::int)
    })
}
pub fn total(c: &Ctx<'_>, monomial: &Value) -> Result<Value> {
    builtin_call(c, "sum", vec![monomial.clone()], vec![], |c, _| {
        let iterator = iter::of(c, monomial)?;
        let mut sum = Value::int(0);
        while let Some(item) = c.host.next_object(&iterator)? {
            sum = crate::raw_ops::binary(c, crate::Arith::Add, &sum, &item)?;
        }
        Ok(sum)
    })
}
pub fn unpack(c: &Ctx<'_>, pair: &Value) -> Result<[Value; 2]> {
    let iterator = iter::of(c, pair)?;
    let mut items = Vec::new();
    for _ in 0..2 {
        match c.host.next_object(&iterator)? {
            Some(item) => items.push(item),
            None => {
                return Err(Error::InvalidArgument(format!(
                    "not enough values to unpack (expected 2, got {})",
                    items.len()
                ))
                .into());
            }
        }
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    Ok([items.remove(0), items.remove(0)])
}
pub fn is_instance(
    c: &Ctx<'_>,
    value: &Value,
    name: &'static str,
    class: &'static ClassSpec,
) -> Result<bool> {
    let test = super::ring_general14::source_instance_of(c, value, MODULE, name, class)?;
    c.host.truthy(&test)
}
pub fn product_print(c: &Ctx<'_>, object: &Value, repr: bool) -> Result<Value> {
    let args = attr::get(c, object, "args")?;
    let iterator = iter::of(c, &args)?;
    let mut parts = Vec::new();
    while let Some(pair) = c.host.next_object(&iterator)? {
        let order = crate::object::slot::get_item(c, &pair, &Value::int(0))?;
        parts.push(text(c, if repr { "repr" } else { "str" }, order)?);
    }
    Ok(Value::Str(
        format!("{}({})", class_name(c, object)?, parts.join(", ")).into(),
    ))
}
pub fn inverse_key(c: &Ctx<'_>, key: &Value, depth: usize) -> Result<Value> {
    if depth >= 1000 {
        return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
    }
    let iterable = base::global_value(c, MODULE, "iterable", Value::Builtin("iterable"))?;
    let yes = if matches!(iterable, Value::Builtin("iterable")) {
        c.host.iterable(key)? || crate::object::list::of(key).is_some()
    } else {
        c.host
            .truthy(&base::construct(c, &iterable, vec![key.clone()], vec![])?)?
    };
    if yes {
        let iterator = iter::of(c, key)?;
        let mut values = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            values.push(inverse_key(c, &value, depth + 1)?);
        }
        Ok(Value::Tuple(values))
    } else {
        crate::raw_ops::negate(c, key)
    }
}
pub fn product_global(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    for flag in [true, false] {
        let args = attr::get(c, value, "args")?;
        let iterator = iter::of(c, &args)?;
        let mut all = true;
        while let Some(pair) = c.host.next_object(&iterator)? {
            let [order, _] = unpack(c, &pair)?;
            if !c
                .host
                .same_object(&attr::get(c, &order, "is_global")?, &Value::Bool(flag))
            {
                all = false;
                break;
            }
        }
        if all {
            return Ok(Value::Bool(flag));
        }
    }
    Ok(Value::None)
}
pub fn inverse_global(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let order = attr::get(c, value, "O")?;
    if c.host
        .same_object(&attr::get(c, &order, "is_global")?, &Value::Bool(true))
    {
        return Ok(Value::Bool(false));
    }
    if c.host
        .same_object(&attr::get(c, &order, "is_global")?, &Value::Bool(false))
    {
        return Ok(Value::Bool(true));
    }
    Ok(Value::None)
}
macro_rules! class {
    ($class:ident,$shape:ident,$name:literal,[$($op:ident),*],[$($base:expr),*],[$($prop:expr),*])=>{
        pub static $class:ClassSpec=ClassSpec {key:concat!("sympy.polys.orderings.",$name),name:$name,module:MODULE,properties:&[$($prop),*],methods:&[$(&$op),*]};
        static $shape:Shape=Shape {class:&$class,layout:Layout::Dict,mro:&[$($base),*]};
    };
}
class!(
    BASE_CLASS,
    BASE_SHAPE,
    "MonomialOrder",
    [
        MONOMIALORDER_DUNDER_REPR,
        MONOMIALORDER_DUNDER_STR,
        MONOMIALORDER_DUNDER_CALL,
        MONOMIALORDER_DUNDER_EQ,
        MONOMIALORDER_DUNDER_HASH,
        MONOMIALORDER_DUNDER_NE
    ],
    [],
    []
);
class!(
    LEX_CLASS,
    LEX_SHAPE,
    "LexOrder",
    [LEXORDER_DUNDER_CALL],
    [&BASE_CLASS],
    []
);
class!(
    GRLEX_CLASS,
    GRLEX_SHAPE,
    "GradedLexOrder",
    [GRADEDLEXORDER_DUNDER_CALL],
    [&BASE_CLASS],
    []
);
class!(
    GREVLEX_CLASS,
    GREVLEX_SHAPE,
    "ReversedGradedLexOrder",
    [REVERSEDGRADEDLEXORDER_DUNDER_CALL],
    [&BASE_CLASS],
    []
);
class!(
    PRODUCT_CLASS,
    PRODUCT_SHAPE,
    "ProductOrder",
    [
        PRODUCTORDER_DUNDER_INIT,
        PRODUCTORDER_DUNDER_CALL,
        PRODUCTORDER_DUNDER_REPR,
        PRODUCTORDER_DUNDER_STR,
        PRODUCTORDER_DUNDER_EQ,
        PRODUCTORDER_DUNDER_HASH
    ],
    [&BASE_CLASS],
    [Property {
        name: "is_global",
        get: product_global,
        set: None
    }]
);
class!(
    INVERSE_CLASS,
    INVERSE_SHAPE,
    "InverseOrder",
    [
        INVERSEORDER_DUNDER_INIT,
        INVERSEORDER_DUNDER_CALL,
        INVERSEORDER_DUNDER_STR,
        INVERSEORDER_DUNDER_EQ,
        INVERSEORDER_DUNDER_HASH
    ],
    [&BASE_CLASS],
    [Property {
        name: "is_global",
        get: inverse_global,
        set: None
    }]
);
crate::register_classes! {BASE_CLASS,LEX_CLASS,GRLEX_CLASS,GREVLEX_CLASS,PRODUCT_CLASS,INVERSE_CLASS,}
crate::register_shapes! {BASE_SHAPE,LEX_SHAPE,GRLEX_SHAPE,GREVLEX_SHAPE,PRODUCT_SHAPE,INVERSE_SHAPE,}
pub static BASE_ATTRS: ClassAttrs = ClassAttrs {
    class: &BASE_CLASS,
    attrs: &[
        ("alias", || Value::None),
        ("is_global", || Value::None),
        ("is_default", || Value::Bool(false)),
    ],
};
pub static LEX_ATTRS: ClassAttrs = ClassAttrs {
    class: &LEX_CLASS,
    attrs: &[
        ("alias", || Value::Str("lex".into())),
        ("is_global", || Value::Bool(true)),
        ("is_default", || Value::Bool(true)),
    ],
};
pub static GRLEX_ATTRS: ClassAttrs = ClassAttrs {
    class: &GRLEX_CLASS,
    attrs: &[
        ("alias", || Value::Str("grlex".into())),
        ("is_global", || Value::Bool(true)),
    ],
};
pub static GREVLEX_ATTRS: ClassAttrs = ClassAttrs {
    class: &GREVLEX_CLASS,
    attrs: &[
        ("alias", || Value::Str("grevlex".into())),
        ("is_global", || Value::Bool(true)),
    ],
};
crate::register_class_attrs! {BASE_ATTRS,LEX_ATTRS,GRLEX_ATTRS,GREVLEX_ATTRS,}

pub fn default_order(index: usize) -> Value {
    static VALUES: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    VALUES.get_or_init(|| {
        let c = Ctx::new(bela_core::Context::global(), &crate::NativeHost);
        let mut values = vec![
            Value::Shared(instance::new(&LEX_CLASS, LEX_CLASS.identity()).object()),
            Value::Shared(instance::new(&GRLEX_CLASS, GRLEX_CLASS.identity()).object()),
            Value::Shared(instance::new(&GREVLEX_CLASS, GREVLEX_CLASS.identity()).object()),
        ];
        for index in 0..3 {
            let inverse =
                Value::Shared(instance::new(&INVERSE_CLASS, INVERSE_CLASS.identity()).object());
            attr::set(&c, &inverse, "O", values[index].clone()).expect("source inverse global");
            values.push(inverse);
        }
        values
    })[index]
        .clone()
}
pub fn default_order_map() -> Value {
    static MAP: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        Value::Dict(
            ["lex", "grlex", "grevlex", "ilex", "igrlex", "igrevlex"]
                .iter()
                .enumerate()
                .map(|(i, name)| (Value::Str((*name).into()), default_order(i)))
                .collect(),
        )
    })
    .clone()
}
pub fn instance_test(
    c: &Ctx<'_>,
    value: &Value,
    name: &'static str,
    fallback: Value,
) -> Result<bool> {
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let builtin = name == "str";
    let class = base::global_value(
        c,
        MODULE,
        name,
        if builtin {
            Value::Builtin("str")
        } else {
            fallback.clone()
        },
    )?;
    let class = if matches!(class, Value::Builtin("str")) {
        fallback
    } else {
        class
    };
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        c.host.truthy(&base::construct(
            c,
            &function,
            vec![value.clone(), class],
            vec![],
        )?)
    }
}
pub fn optional_attr(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Option<Value>> {
    match attr::get(c, value, name) {
        Ok(value) => Ok(Some(value)),
        Err(error) if crate::error::exception_class(&error) == Some("AttributeError") => Ok(None),
        Err(error) => Err(error),
    }
}
/// Sequential runtime preparation of the source key protocol; no ordering
/// algorithm or public argument codec lives in the adapter. Tags report the
/// exact source continuation so error formatting remains owned here.
pub static PREPARE_KEY: crate::payload::CapabilitySpec = crate::payload::CapabilitySpec {
    key: "polys.ordering.prepare_key",
    native: |_, _, _| Ok(crate::payload::Attempt::Declined),
};
pub const KEY_READY: i64 = 0;
pub const KEY_MISSING: i64 = 1;
pub const KEY_NOT_CALLABLE: i64 = 2;

pub fn key_function(c: &Ctx<'_>, mut order: Value, gens: Value) -> Result<Value> {
    if matches!(gens, Value::None)
        && let Some(result) = c.host.owner_service(&PREPARE_KEY, &[order.clone()])
    {
        let Value::Tuple(values) = result? else {
            unreachable!("ordering preparation packet")
        };
        match &values[0] {
            Value::Int(tag) if *tag == KEY_READY.into() => return Ok(values[1].clone()),
            Value::Int(tag) if *tag == KEY_MISSING.into() => {
                return Err(Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {}",
                    text(c, "repr", values[1].clone())?
                ))
                .into());
            }
            Value::Int(tag) if *tag == KEY_NOT_CALLABLE.into() => {
                return Err(Error::InvalidArgument(format!(
                    "monomial ordering specification must be a string or a callable, got {}",
                    text(c, "str", values[1].clone())?
                ))
                .into());
            }
            _ => unreachable!("ordering preparation tag"),
        }
    }
    if c.host.same_object(&order, &Value::None) {
        order = base::global_value(c, MODULE, "lex", default_order(0))?;
    }
    if instance_test(c, &order, "Symbol", Value::Class("Symbol".into()))? {
        order = Value::Str(text(c, "str", order)?.into());
    }
    if instance_test(c, &order, "str", Value::Class("builtins.str".into()))? {
        let mapping = base::global_value(c, MODULE, "_monomial_key", default_order_map())?;
        order = match crate::object::slot::get_item(c, &mapping, &order) {
            Ok(order) => order,
            Err(error) if crate::error::exception_class(&error) == Some("KeyError") => {
                return Err(Error::InvalidArgument(format!(
                    "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {}",
                    text(c, "repr", order)?
                ))
                .into());
            }
            Err(error) => return Err(error),
        };
    }
    if optional_attr(c, &order, "__call__")?.is_none() {
        return Err(Error::InvalidArgument(format!(
            "monomial ordering specification must be a string or a callable, got {}",
            text(c, "str", order)?
        ))
        .into());
    }
    if c.host.same_object(&gens, &Value::None) {
        return Ok(order);
    }
    Ok(crate::object::callable::function(
        crate::object::callable::Function {
            op: &GENS_KEY,
            captures: Value::Tuple(vec![order, gens]),
            capture_names: &["order", "gens"],
            defaults: vec![],
            name: "_order",
            qualname: "monomial_key.<locals>._order",
            module: MODULE,
        },
    ))
}
pub static GENS_KEY: Op = Op::function(
    "_monomial_order_gens_key15",
    "sympy_bela._runtime._monomial_order_gens_key15",
    &[pos("captures", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let environment = iter::items(c, &a.value(0))?;
        let as_poly = attr::get(c, &a.value(1), "as_poly")?;
        let poly = base::call_star(c, &as_poly, &environment[1], vec![])?;
        let degrees = attr::call(c, &poly, "degree_list", vec![])?;
        base::construct(c, &environment[0], vec![degrees], vec![])
    },
)
.borrow_objects();
pub fn build_product(c: &Ctx<'_>, arg: Value, gens: Value) -> Result<Value> {
    let indexes = crate::object::dict::new(crate::object::dict::Flavor::Dict);
    let iterator = iter::of(c, &gens)?;
    let mut i = 0usize;
    while let Some(generator) = c.host.next_object(&iterator)? {
        crate::object::dict::set_item(
            c,
            &indexes,
            generator,
            Value::Int(num_bigint::BigInt::from(i).into()),
        )?;
        i += 1;
    }
    let iterator = iter::of(c, &arg)?;
    let mut orders = Vec::new();
    while let Some(expr) = c.host.next_object(&iterator)? {
        let name = crate::object::slot::get_item(c, &expr, &Value::int(0))?;
        let variables = crate::object::slot::get_item(
            c,
            &expr,
            &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: Value::int(1),
                stop: Value::None,
                step: Value::None,
                original: None,
            })),
        )?;
        let order = base::call_helper(c, MODULE, "monomial_key", vec![name.clone()], |c, args| {
            key_function(c, args[0].clone(), Value::None)
        })?;
        let getter = base::global_value(
            c,
            MODULE,
            "_ItemGetter",
            Value::ClassIdentity(super::order_getter9::CLASS.identity()),
        )?;
        let iterator = iter::of(c, &variables)?;
        let generator = crate::object::generator::generator(
            vec![Value::Shared(indexes.object()), iterator],
            index_step,
        );
        let selector = base::construct(c, &getter, vec![generator], vec![])?;
        orders.push(Value::Tuple(vec![order, selector]));
    }
    let class = base::global_value(
        c,
        MODULE,
        "ProductOrder",
        Value::ClassIdentity(PRODUCT_CLASS.identity()),
    )?;
    base::construct(c, &class, orders, vec![])
}
pub fn index_step(c: &Ctx<'_>, values: &mut Vec<Value>) -> Result<Option<Value>> {
    match c.host.next_object(&values[1])? {
        Some(key) => crate::object::slot::get_item(c, &values[0], &key).map(Some),
        None => Ok(None),
    }
}

/// Stateless lowering of a known source order owner to its mathematical enum.
pub fn canonical(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<Option<bela_polys::orderings::MonomialOrder>> {
    canonical_at(c, value, 0)
}
fn atomic_order(spec: &'static ClassSpec) -> Option<bela_polys::orderings::MonomialOrder> {
    use bela_polys::orderings::MonomialOrder as Order;
    [
        (&LEX_CLASS, Order::Lex),
        (&GRLEX_CLASS, Order::Grlex),
        (&GREVLEX_CLASS, Order::Grevlex),
    ]
    .into_iter()
    .find_map(|(class, order)| std::ptr::eq(spec, class).then_some(order))
}
pub fn canonical_at(
    c: &Ctx<'_>,
    value: &Value,
    depth: usize,
) -> Result<Option<bela_polys::orderings::MonomialOrder>> {
    if depth >= 1000 {
        return Err(Error::Recursion("maximum recursion depth exceeded".into()).into());
    }
    use bela_polys::orderings::MonomialOrder as Order;
    // Atomic order classes have no mathematical instance fields. Metadata is
    // sufficient; composite/inverse orders still read their live source data.
    if let Some(spec) = c.host.native_instance_spec(value)?
        && let Some(order) = atomic_order(spec)
    {
        return Ok(Some(order));
    }
    let shared = match value {
        Value::Shared(shared) => Some(shared.clone()),
        _ => c.host.shared_object(value)?,
    };
    let Some(shared) = shared else {
        return Ok(None);
    };
    let Some(state) = instance::of(&Value::Shared(shared)) else {
        return Ok(None);
    };
    let spec = instance::spec(&state)?;
    if let Some(order) = atomic_order(spec) {
        return Ok(Some(order));
    }
    if std::ptr::eq(spec, &INVERSE_CLASS) {
        return Ok(canonical_at(c, &attr::get(c, value, "O")?, depth + 1)?.map(Order::inverse));
    }
    Ok(None)
}

pub fn builtin_call(
    c: &Ctx<'_>,
    name: &'static str,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
    native: impl FnOnce(&Ctx<'_>, Vec<Value>) -> Result<Value>,
) -> Result<Value> {
    let function = base::global_value(c, MODULE, name, Value::Builtin(name))?;
    if matches!(function,Value::Builtin(actual) if actual==name) {
        native(c, args)
    } else {
        base::construct(c, &function, args, kwargs)
    }
}
