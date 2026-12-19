//! Deprecated RawMatrix domain inference, with runtime operations preserved.
use crate::object::{attr, base, slot};
use crate::op::{Ty, pos};
use crate::ops::slim_po1::slim_po1_options::instance;
use crate::{Args, Ctx, Op, Result, Value};
use num_traits::ToPrimitive;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn size(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    let n = c.host.index_integer(v)?.to_big();
    n.to_usize().ok_or_else(|| {
        Error::Overflow(
            if n.sign() == num_bigint::Sign::Minus {
                "can't convert negative int to unsigned"
            } else {
                "int too big to convert"
            }
            .into(),
        )
        .into()
    })
}

fn global(c: &Ctx<'_>, m: &str, n: &str) -> Result<Value> {
    base::global_value(c, m, n, Value::Class(n.into()))
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let m = a.value(0);
    base::call_global(
        c,
        "sympy.utilities.exceptions",
        "sympy_deprecation_warning",
        vec![Value::str(
            "\n            The RawMatrix class is deprecated. Use either DomainMatrix or\n            Matrix instead.\n            ",
        )],
        vec![
            ("deprecated_since_version".into(), Value::str("1.9")),
            (
                "active_deprecations_target".into(),
                Value::str("deprecated-rawmatrix"),
            ),
            ("stacklevel".into(), Value::int(3)),
        ],
        |_, _| Ok(Value::None),
    )?;
    let zz = base::global_value(
        c,
        "sympy.polys.domains",
        "ZZ",
        Value::Domain(bela_polys::domain::Dom::ZZ),
    )?;
    let qq = base::global_value(
        c,
        "sympy.polys.domains",
        "QQ",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )?;
    let integer = global(c, "sympy.core", "Integer")?;
    let rational = global(c, "sympy.core", "Rational")?;
    let rows = size(c, &attr::get(c, &m, "rows")?)?;
    let cols = size(c, &attr::get(c, &m, "cols")?)?;
    let mut domain = zz.clone();
    for i in 0..rows {
        for j in 0..cols {
            let key = Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)]);
            let val = slot::get_item(c, &m, &key)?;
            let is_poly = match attr::get(c, &val, "is_Poly") {
                Ok(v) => c.host.truthy(&v)?,
                Err(_) => false,
            };
            let (k, v) = if is_poly {
                (
                    slot::get_item(
                        c,
                        &attr::get(c, &val, "domain")?,
                        &attr::get(c, &val, "gens")?,
                    )?,
                    attr::call(c, &val, "as_expr", vec![])?,
                )
            } else if attr::has(c, &val, "parent")? {
                let k = attr::call(c, &val, "parent", vec![])?;
                let v = attr::call(c, &k, "to_sympy", vec![val.clone()])?;
                (k, v)
            } else if instance(c, &val, "builtins.int")? || c.host.instance_of(&val, &integer)? {
                (
                    zz.clone(),
                    base::call_global(
                        c,
                        "sympy.core",
                        "sympify",
                        vec![val.clone()],
                        vec![],
                        |c, a| c.host.sympify(c.core, &a[0]),
                    )?,
                )
            } else if c.host.instance_of(&val, &rational)? {
                (qq.clone(), val.clone())
            } else {
                let mut found = None;
                for k in [&zz, &qq] {
                    if c.host
                        .truthy(&attr::call(c, k, "of_type", vec![val.clone()])?)?
                    {
                        found = Some((k.clone(), attr::call(c, k, "to_sympy", vec![val.clone()])?));
                        break;
                    }
                }
                found.ok_or_else(|| Error::Type(String::new()))?
            };
            domain = attr::call(c, &domain, "unify", vec![k])?;
            slot::set_item(c, &m, key, v)?;
        }
    }
    attr::set(c, &m, "ring", domain)?;
    Ok(Value::None)
}
pub static RAW_MATRIX_INIT: Op = Op::function(
    "_raw_matrix_init",
    "sympy_bela._runtime._po1_raw_matrix_init",
    &[pos("m", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();
crate::register_ops! {RAW_MATRIX_INIT}
