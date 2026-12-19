//! `sympy.assumptions.cnf.Literal` on the generic object model: a plain
//! dict-layout class with its own `__eq__`/`__hash__`, so its instances are
//! content keys in engine dicts and sets (contract A2.4; CNF's clauses are
//! frozensets of Literals). Each kernel follows SymPy's source call site by
//! call site; `Not`, `AND`, `OR` and `Literal` are the module's live
//! globals.
use crate::object::base::{self, Base};
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, compare, instance};
use crate::op::{Lit, Ty, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! {
    LITERAL_NEW, LITERAL_RCALL, LITERAL_INVERT, LITERAL_STR, LITERAL_REPR, LITERAL_EQ,
    LITERAL_HASH,
}
crate::register_classes! { LITERAL, }

pub static LITERAL: ClassSpec = ClassSpec {
    key: "sympy.assumptions.cnf.Literal",
    name: "Literal",
    module: "sympy.assumptions.cnf",
    properties: &[Property {
        name: "arg",
        get: prop_arg,
        set: None,
    }],
    methods: &[
        &LITERAL_NEW,
        &LITERAL_RCALL,
        &LITERAL_INVERT,
        &LITERAL_STR,
        &LITERAL_REPR,
        &LITERAL_EQ,
        &LITERAL_HASH,
    ],
};

/// `isinstance(v, (G1, G2, ...))` for module globals `names`: the live
/// classes with a runtime, `native` without one.
fn isinstance(c: &Ctx<'_>, v: &Value, names: &[&str], native: bool) -> Result<bool> {
    if !c.host.exports_containers() {
        return Ok(native);
    }
    let classes = names
        .iter()
        .map(|n| c.host.module_value(LITERAL.module, n, Value::None))
        .collect::<Result<Vec<_>>>()?;
    let r = c.host.call_function(
        "builtins",
        "isinstance",
        vec![v.clone(), Value::Tuple(classes)],
        vec![],
    )?;
    c.truthy(&r)
}

/// Whether `v` is a native Literal, AND, OR, or a subclass.
fn native_literal(v: &Value) -> bool {
    instance::of(v)
        .and_then(|s| instance::spec(&s).ok())
        .is_some_and(|spec| {
            crate::object::class::mro(spec).any(|s| {
                std::ptr::eq(s, &LITERAL)
                    || std::ptr::eq(s, &super::tier1_nnf::AND)
                    || std::ptr::eq(s, &super::tier1_nnf::OR)
            })
        })
}

/// `Literal.__new__(cls, lit, is_Not=False)`.
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (cls, mut lit, mut is_not) = (a.value(0), a.value(1), a.value(2));
    let native_not = matches!(&lit, Value::Expr(e) if bela_core::order::class_name(e) == "Not");
    if isinstance(c, &lit, &["Not"], native_not)? {
        let args = attr::get(c, &lit, "args")?;
        lit = c
            .host
            .tuple_items(&c.host.tuple_value(&args)?)?
            .into_iter()
            .next()
            .ok_or_else(|| bela_core::Error::Index("tuple index out of range".into()))?;
        is_not = Value::Bool(true);
    } else if isinstance(c, &lit, &["AND", "OR", "Literal"], native_literal(&lit))? {
        return if c.truthy(&is_not)? {
            invert_value(c, &lit)
        } else {
            Ok(lit)
        };
    }
    let obj = base::call_on_class(
        c,
        Base::Named("builtins", "object"),
        "__new__",
        vec![cls],
        vec![],
    )?;
    attr::set(c, &obj, "lit", lit)?;
    attr::set(c, &obj, "is_Not", is_not)?;
    Ok(obj)
}

/// `~v`.
pub fn invert_value(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c
            .host
            .call_function("operator", "invert", vec![v.clone()], vec![]);
    }
    attr::call(c, v, "__invert__", vec![])
}

fn prop_arg(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    attr::get(c, this, "lit")
}

/// `type(self)(f(expr), self.is_Not)`, `f` the literal itself when callable,
/// else its `apply`.
fn rcall(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, expr) = (a.value(0), a.value(1));
    let lit = attr::get(c, &this, "lit")?;
    let lit = if c.host.is_callable(&lit) {
        c.host.call_object(&lit, vec![expr])?
    } else {
        attr::call(c, &lit, "apply", vec![expr])?
    };
    let is_not = attr::get(c, &this, "is_Not")?;
    base::construct(c, &base::type_of(c, &this)?, vec![lit, is_not], vec![])
}

/// `Literal(self.lit, not self.is_Not)` through the module's `Literal`.
fn invert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let lit = attr::get(c, &this, "lit")?;
    let is_not = Value::Bool(!c.truthy(&attr::get(c, &this, "is_Not")?)?);
    base::call_global(
        c,
        LITERAL.module,
        "Literal",
        vec![lit, is_not],
        vec![],
        |c, args| base::construct(c, &Value::ClassIdentity(LITERAL.identity()), args, vec![]),
    )
}

/// `type(self).__name__`.
fn type_name(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    match base::type_of(c, this)? {
        Value::ClassIdentity(class) => Ok(Value::str(&class.info()?.name)),
        t => c.host.borrow_attr(&t, "__name__"),
    }
}

fn text(c: &Ctx<'_>, v: &Value) -> Result<String> {
    match v {
        Value::Str(s) => Ok(s.to_string()),
        v => c.host.to_str(v),
    }
}

/// `'{}({}, {})'.format(type(self).__name__, self.lit, self.is_Not)`.
fn str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let name = type_name(c, &this)?;
    let (lit, is_not) = (attr::get(c, &this, "lit")?, attr::get(c, &this, "is_Not")?);
    Ok(Value::str(&format!(
        "{}({}, {})",
        text(c, &name)?,
        text(c, &lit)?,
        text(c, &is_not)?
    )))
}

/// `self.arg == other.arg and self.is_Not == other.is_Not`.
fn eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, other) = (a.value(0), a.value(1));
    let (x, y) = (attr::get(c, &this, "arg")?, attr::get(c, &other, "arg")?);
    let first = compare::rich_equal(c, &x, &y)?;
    if !c.truthy(&first)? {
        return Ok(first);
    }
    let (x, y) = (
        attr::get(c, &this, "is_Not")?,
        attr::get(c, &other, "is_Not")?,
    );
    compare::rich_equal(c, &x, &y)
}

/// `hash((type(self).__name__, self.arg, self.is_Not))`.
fn hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let t = Value::Tuple(vec![
        type_name(c, &this)?,
        attr::get(c, &this, "arg")?,
        attr::get(c, &this, "is_Not")?,
    ]);
    let h = if c.host.exports_containers() {
        c.host.hash_value(&t)?
    } else {
        crate::object::key::hash(&t)?
    };
    Ok(Value::int(h))
}

macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("Literal.", $name),
            concat!("sympy.assumptions.cnf.Literal.", $name),
            "Literal",
            $params,
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}

pub static LITERAL_NEW: Op = Op::method(
    "Literal.__new__",
    "sympy.assumptions.cnf.Literal.__new__",
    "Literal",
    &[
        pos("cls", Ty::Any),
        pos("lit", Ty::Any),
        opt("is_Not", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    new,
)
.borrow_objects()
.staticmethod();
method!(
    LITERAL_RCALL,
    "rcall",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    rcall
);
method!(
    LITERAL_INVERT,
    "__invert__",
    &[pos("self", Ty::Any)],
    invert
);
method!(LITERAL_STR, "__str__", &[pos("self", Ty::Any)], str);
method!(LITERAL_REPR, "__repr__", &[pos("self", Ty::Any)], str);
method!(
    LITERAL_EQ,
    "__eq__",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    eq
);
method!(LITERAL_HASH, "__hash__", &[pos("self", Ty::Any)], hash);
