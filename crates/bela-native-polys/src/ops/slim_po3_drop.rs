//! Source-level generator removal from a sparse parent.
use crate::object::{attr, base, generator, iter, list, set, slot};
use crate::op::{Ty, posonly, varargs};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.rings";

pub static DROP: Op = Op::method(
    "PolyRing.drop",
    "sympy.polys.rings.PolyRing.drop",
    "PolyRing",
    &[posonly("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    drop_generators,
)
.borrow_objects();

pub static GETITEM: Op = Op::method(
    "PolyRing.__getitem__",
    "sympy.polys.rings.PolyRing.__getitem__",
    "PolyRing",
    &[posonly("self", Ty::Any), posonly("key", Ty::Any)],
    Ty::Any,
    |c, args| {
        let this = args.value(0);
        let symbols = slot::get_item(c, &attr::get(c, &this, "symbols")?, &args.value(1))?;
        if !c.host.truthy(&symbols)? {
            attr::get(c, &this, "domain")
        } else {
            attr::call_kw(c, &this, "clone", vec![], vec![("symbols".into(), symbols)])
        }
    },
)
.borrow_objects();

fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn invoke(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    base::construct(c, function, args, vec![])
}
fn append_if_kept(
    c: &Ctx<'_>,
    symbols: &Value,
    indices: &Value,
    index: &Value,
    symbol: Value,
) -> Result<()> {
    if !slot::contains(c, indices, index)? {
        attr::call(c, symbols, "append", vec![symbol])?;
    }
    Ok(())
}
fn drop_generators(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let this = args.value(0);
    // Source evaluates both constructors before loading self.index.
    let set_function = global(c, "set")?;
    let map_function = global(c, "map")?;
    let index_function = attr::get(c, &this, "index")?;
    let arguments = Value::Tuple(args.varargs.clone());
    let mapped = if matches!(map_function, Value::Builtin("map")) {
        generator::generator(
            vec![index_function, iter::of(c, &arguments)?],
            |c, locals| {
                let Some(value) = c.host.next_object(&locals[1])? else {
                    return Ok(None);
                };
                invoke(c, &locals[0], vec![value]).map(Some)
            },
        )
    } else {
        invoke(c, &map_function, vec![index_function, arguments])?
    };
    let indices = if matches!(set_function, Value::Builtin("set")) {
        Value::Shared(set::from_iterable(c, set::Flavor::Set, &mapped)?.object())
    } else {
        invoke(c, &set_function, vec![mapped])?
    };
    let enumerate = global(c, "enumerate")?;
    let original = attr::get(c, &this, "symbols")?;
    let native_enumerate = matches!(enumerate, Value::Builtin("enumerate"));
    let sequence = if native_enumerate {
        original
    } else {
        invoke(c, &enumerate, vec![original])?
    };
    let iterator = iter::of(c, &sequence)?;
    let symbols = Value::Shared(list::new(vec![]).object());
    if native_enumerate {
        let mut index = 0i64;
        while let Some(symbol) = c.host.next_object(&iterator)? {
            append_if_kept(c, &symbols, &indices, &Value::int(index), symbol)?;
            index += 1;
        }
    } else {
        while let Some(pair) = c.host.next_object(&iterator)? {
            let [index, symbol] =
                crate::ops::polys::sparse_element_general14::unpack_pair(c, &pair)?;
            append_if_kept(c, &symbols, &indices, &index, symbol)?;
        }
    }
    if !c.host.truthy(&symbols)? {
        attr::get(c, &this, "domain")
    } else {
        attr::call_kw(c, &this, "clone", vec![], vec![("symbols".into(), symbols)])
    }
}
/// Preserve source attribute evaluation, including repeated reads of domain.
pub static TO_GROUND: Op = Op::method(
    "PolyRing.to_ground",
    "sympy.polys.rings.PolyRing.to_ground",
    "PolyRing",
    &[posonly("self", Ty::Any)],
    Ty::Any,
    |c, args| {
        let this = args.value(0);
        // Detached immutable carriers retain their typed protocol, just as
        // index does. Source parents always use their live fields below.
        if let Some((ring, false)) = crate::models::transport::ring(&(&this)) {
            use bela_polys::domain::Dom;
            let ground = match &ring.dom {
                Dom::Poly(inner) | Dom::Frac(inner) => Some(inner.dom.clone()),
                Dom::Alg(_) => Some(Dom::QQ),
                _ => None,
            };
            return match ground {
                Some(domain) => Ok(Value::Ring(
                    super::slim_po3_parents::build(
                        c,
                        ring.symbols
                            .iter()
                            .map(bela_polytools::bridge::gen_expr)
                            .collect(),
                        domain,
                        ring.order,
                    )?,
                    false,
                )),
                None => Err(crate::NativeError::raised(
                    c,
                    MODULE,
                    "ValueError",
                    vec![Value::str(&format!(
                        "{} is not a composite domain",
                        c.host.to_str(&Value::Domain(ring.dom.clone()))?
                    ))],
                )),
            };
        }
        let domain = attr::get(c, &this, "domain")?;
        let composite = attr::get(c, &domain, "is_Composite")?;
        let composite = if c.host.truthy(&composite)? {
            true
        } else {
            let function = global(c, "hasattr")?;
            let domain = attr::get(c, &this, "domain")?;
            if matches!(function, Value::Builtin("hasattr")) {
                attr::has(c, &domain, "domain")?
            } else {
                let result = invoke(c, &function, vec![domain, Value::str("domain")])?;
                c.host.truthy(&result)?
            }
        };
        if composite {
            let clone = attr::get(c, &this, "clone")?;
            let domain = attr::get(c, &this, "domain")?;
            let ground = attr::get(c, &domain, "domain")?;
            base::construct(c, &clone, vec![], vec![("domain".into(), ground)])
        } else {
            let domain = attr::get(c, &this, "domain")?;
            Err(crate::NativeError::raised(
                c,
                MODULE,
                "ValueError",
                vec![Value::str(&format!(
                    "{} is not a composite domain",
                    c.host.to_str(&domain)?
                ))],
            ))
        }
    },
)
.borrow_objects();
crate::register_ops! { DROP, GETITEM, TO_GROUND }
