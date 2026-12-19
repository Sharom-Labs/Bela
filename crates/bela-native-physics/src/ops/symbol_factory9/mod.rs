//! Second-quantization symbol factory, scaffolded by `just new-op --class`.
use crate::object::{
    attr, base,
    class::{ClassSpec, Property},
};
use crate::{Args, Ctx, Op, Result, Ty, Value, op::pos};
use bela_core::Error;
pub const MODULE: &str = "sympy.physics.secondquant";

pub static SYMBOLFACTORY_DUNDER_INIT: Op = Op::method(
    "_SymbolFactory.__init__",
    "sympy.physics.secondquant._SymbolFactory.__init__",
    "_SymbolFactory",
    &[pos("self", Ty::Any), pos("label", Ty::Any)],
    Ty::Any,
    initialize,
)
.borrow_objects();
pub fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "_counterVar", Value::int(0))?;
    attr::set(c, &this, "_label", a.value(1))?;
    Ok(Value::None)
}
pub static SYMBOLFACTORY_SET_COUNTER: Op = Op::method(
    "_SymbolFactory._set_counter",
    "sympy.physics.secondquant._SymbolFactory._set_counter",
    "_SymbolFactory",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    Ty::Any,
    |c, a| {
        attr::set(c, &a.value(0), "_counterVar", a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static SYMBOLFACTORY_NEXT: Op = Op::method(
    "_SymbolFactory._next",
    "sympy.physics.secondquant._SymbolFactory._next",
    "_SymbolFactory",
    &[pos("self", Ty::Any)],
    Ty::Any,
    next,
)
.borrow_objects();
pub fn next(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    // Tuple construction precedes either string-conversion callback.
    let label = attr::get(c, &this, "_label")?;
    let counter = attr::get(c, &this, "_counterVar")?;
    let text = if c.host.exports_containers() {
        c.host.call_method_preserving(
            &Value::str("%s%i"),
            "__mod__",
            vec![Value::Tuple(vec![label, counter])],
            vec![],
        )?
    } else {
        let label = c.host.to_str(&label)?;
        if !matches!(
            counter,
            Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::Expr(_)
        ) {
            return Err(Error::Type(format!(
                "%d format: a real number is required, not {}",
                c.host.type_name(&counter)
            ))
            .into());
        }
        Value::str(&format!("{label}{}", c.host.int(&counter)?))
    };
    let symbol = base::call_global(c, MODULE, "Symbol", vec![text], vec![], |c, args| {
        Ok(Value::Expr(c.core.symbol(&c.string(&args[0], "name")?)))
    })?;
    // Symbol construction and formatting can both replace the counter.
    let current = attr::get(c, &this, "_counterVar")?;
    let incremented = if c.host.exports_containers() {
        c.host
            .call_function("operator", "iadd", vec![current, Value::int(1)], vec![])?
    } else {
        crate::raw_ops::binary(c, crate::Arith::Add, &current, &Value::int(1))?
    };
    attr::set(c, &this, "_counterVar", incremented)?;
    Ok(symbol)
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.secondquant._SymbolFactory",
    name: "_SymbolFactory",
    module: MODULE,
    properties: &[Property {
        name: "_counter",
        get: |c, this| attr::get(c, this, "_counterVar"),
        set: None,
    }],
    methods: &[
        &SYMBOLFACTORY_DUNDER_INIT,
        &SYMBOLFACTORY_SET_COUNTER,
        &SYMBOLFACTORY_NEXT,
    ],
};
crate::register_classes! { CLASS, }
crate::register_ops! { SYMBOLFACTORY_DUNDER_INIT, SYMBOLFACTORY_SET_COUNTER, SYMBOLFACTORY_NEXT, }
