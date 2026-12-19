//! Polynomial algorithm configuration through the shared operation table.
use crate::object::{attr, base};
use crate::op::{Lit, Ty, opt, pos};
use crate::ops::slim_po1::slim_po1_options::{instance, items, none, string, text};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
use bela_polys::polyconfig::{self as cfg, Value as ConfigValue};

fn value(c: &Ctx<'_>, v: &Value) -> Result<ConfigValue> {
    if instance(c, v, "builtins.bool")? {
        return Ok(ConfigValue::Bool(c.host.truthy(v)?));
    }
    if instance(c, v, "builtins.int")? {
        return Ok(ConfigValue::Int(c.index(v, "value")?));
    }
    if let Some(s) = text(c, v)? {
        return Ok(ConfigValue::Str(s));
    }
    Err(Error::Type(format!(
        "unsupported configuration value {}",
        c.host.repr(v)?
    ))
    .into())
}
fn output(v: ConfigValue) -> Value {
    match v {
        ConfigValue::Bool(b) => Value::Bool(b),
        ConfigValue::Int(n) => Value::int(n),
        ConfigValue::Str(s) => Value::str(&s),
    }
}
pub fn setup(c: &Ctx<'_>, key: &str, v: &Value) -> Result<()> {
    let v = if none(c, v) { None } else { Some(value(c, v)?) };
    cfg::setup(key, v).map_err(|s| Error::Key(s).into())
}
fn configure(c: &Ctx<'_>, _: &Args) -> Result<Value> {
    let keys = cfg::DEFAULTS.iter().map(|(k, _)| *k).chain([
        "GF_IRRED_METHOD",
        "GF_FACTOR_METHOD",
        "GROEBNER",
    ]);
    let environ = base::global_value(c, "os", "environ", Value::None)?;
    for key in keys {
        let text = if c.host.exports_containers() {
            let v = attr::call(
                c,
                &environ,
                "get",
                vec![Value::str(&format!("SYMPY_{key}"))],
            )?;
            if none(c, &v) {
                None
            } else {
                Some(string(c, &v, "value")?)
            }
        } else {
            std::env::var(format!("SYMPY_{key}")).ok()
        };
        let v = text.map(|s| cfg::parse_configuration_value(&s));
        cfg::setup(key, v).map_err(Error::Key)?;
    }
    Ok(Value::None)
}
pub fn enter(c: &Ctx<'_>, d: &Value, reset: bool) -> Result<Value> {
    let keys = attr::call(c, d, "keys", vec![])?;
    for key in items(c, &keys)? {
        let v = if reset {
            Value::None
        } else {
            crate::object::slot::get_item(c, d, &key)?
        };
        setup(c, &string(c, &key, "key")?, &v)?;
    }
    Ok(Value::None)
}
pub static SETUP: Op = Op::function(
    "setup",
    "sympy.polys.polyconfig.setup",
    &[pos("key", Ty::Str), opt("value", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        setup(c, &c.string(&a.value(0), "key")?, &a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static QUERY: Op = Op::function(
    "query",
    "sympy.polys.polyconfig.query",
    &[pos("key", Ty::Str)],
    Ty::Any,
    |c, a| {
        Ok(cfg::query(&c.string(&a.value(0), "key")?)
            .map(output)
            .unwrap_or(Value::None))
    },
);
pub static CONFIGURE: Op = Op::function(
    "configure",
    "sympy.polys.polyconfig.configure",
    &[],
    Ty::Any,
    configure,
);
pub static ENTER: Op = Op::function(
    "_po1_config_enter",
    "sympy_bela._runtime._po1_config_enter",
    &[pos("items", Ty::Any)],
    Ty::Any,
    |c, a| enter(c, &a.value(0), false),
)
.borrow_objects();
pub static EXIT: Op = Op::function(
    "_po1_config_exit",
    "sympy_bela._runtime._po1_config_exit",
    &[pos("items", Ty::Any)],
    Ty::Any,
    |c, a| enter(c, &a.value(0), true),
)
.borrow_objects();
crate::register_ops! {SETUP,QUERY,CONFIGURE,ENTER,EXIT}
