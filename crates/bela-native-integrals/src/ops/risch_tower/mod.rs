//! Shared Risch tower ownership, construction, and level operations.
use crate::op::{Lit, Ty, opt, pos};
use crate::{Ctx, NativeError, Op, Result, Value};
use std::sync::{Arc, Mutex};
use bela_core::Error;
use bela_integrals::risch::DiffExt;
use bela_integrals::risch::RischError;
use bela_integrals::risch::extension::HandleFirst;

pub type Tower = Arc<Mutex<DiffExt>>;

pub fn risch_error(error: RischError) -> NativeError {
    match error {
        RischError::Err(error) => error.into(),
        RischError::NonElementary => NativeError::Raised {
            module: "sympy.integrals.risch",
            class: "NonElementaryIntegralException",
            args: vec![],
            message: String::new(),
        },
    }
}

/// Public Python facades carry the same tower as a C value, not a copy.
pub fn tower(ctx: &Ctx<'_>, value: &Value) -> Result<Tower> {
    if let Some(tower) = bela_native_integrals_support::diffext::retain(value) {
        return Ok(tower);
    }
    let value = ctx.host.get_attr(value, "_de")?;
    bela_native_integrals_support::diffext::retain(&value).ok_or_else(|| {
        Error::Type(format!(
            "expected a differential extension, got {}",
            ctx.host.type_name(&value)
        )).into()
    })
}

pub fn run<T: Send>(
    ctx: &Ctx<'_>,
    value: &Value,
    f: impl FnOnce(&mut DiffExt) -> bela_integrals::risch::RResult<T> + Send,
) -> Result<T> {
    let de = tower(ctx, value)?;
    ctx.detached(move || {
        let mut state = de.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut state)
    })
    .map_err(risch_error)
}

pub static BUILD: Op = Op::function(
    "_diffext_build",
    "sympy_bela._runtime.diffext_build",
    &[
        pos("f", Ty::Any),
        pos("x", Ty::Any),
        opt("handle_first", Ty::Any, Lit::Str("log")),
        opt("dummy", Ty::Any, Lit::Bool(false)),
        opt("rewrite_complex", Ty::Any, Lit::None),
        opt("level", Ty::Any, Lit::Int(-1)),
    ],
    Ty::Any,
    |ctx, a| {
        let (f, x) = (
            ctx.sympify_expr(&a.value(0))?,
            ctx.sympify_expr(&a.value(1))?,
        );
        let handle = HandleFirst::from_name(&ctx.host.to_str(&a.value(2))?)?;
        let dummy = a.truthy(ctx, 3)?;
        let rewrite = if a.value(4).is_none() {
            None
        } else {
            Some(a.truthy(ctx, 4)?)
        };
        let level = ctx.host.index_integer(&a.value(5))?;
        let mut de = ctx
            .detached(|| DiffExt::build(ctx.core, &f, &x, handle, dummy, rewrite))
            .map_err(risch_error)?;
        let level = level
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()))?;
        while de.level > level {
            de.decrement_level()?;
        }
        while de.level < level {
            de.increment_level()?;
        }
        Ok(bela_native_integrals_support::diffext::value(Arc::new(Mutex::new(de))))
    },
);

/// Metadata access for foreign callers constructing an owned tower.
pub static LEVEL: Op = Op::function(
    "_diffext_level",
    "sympy_bela._runtime.diffext_level",
    &[pos("value", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let de = tower(ctx, &a.value(0))?;
        let level = de.lock().unwrap_or_else(|e| e.into_inner()).level;
        Ok(Value::int(level))
    },
);

macro_rules! level_method {
    ($name:ident, $method:ident) => {
        pub static $name: Op = Op::function(
            concat!("_diffext_", stringify!($method)),
            concat!("sympy_bela._runtime.diffext_", stringify!($method)),
            &[pos("value", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let tower = tower(ctx, &a.value(0))?;
                tower.lock().unwrap_or_else(|e| e.into_inner()).$method()?;
                Ok(Value::None)
            },
        );
    };
}
level_method!(INCREMENT, increment_level);
level_method!(DECREMENT, decrement_level);

pub static INDICES: Op = Op::function(
    "_diffext_indices",
    "sympy_bela._runtime.diffext_indices",
    &[pos("value", Ty::Any), pos("extension", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let de = tower(ctx, &a.value(0))?;
        // Do not hold the tower lock while an explicit user's equality hook runs.
        let labels = de
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .exts
            .clone()
            .ok_or_else(|| Error::Type("'NoneType' object is not iterable".into()))?;
        let mut indices = Vec::new();
        for (i, label) in labels.into_iter().enumerate() {
            let label = label.map(|s| Value::Str(s.into())).unwrap_or(Value::None);
            if ctx.host.eq(&label, &a.value(1))? {
                indices.push(Value::int(i as i64));
            }
        }
        Ok(Value::List(indices))
    },
);

/// Formal towers built from caller-owned derivative polynomials.
pub static GIVEN: Op = Op::function(
    "_diffext_given",
    "sympy_bela._runtime.diffext_given",
    &[pos("D", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let value = a.value(0);
        let values = match value {
            Value::List(xs) | Value::Tuple(xs) => xs,
            _ => ctx
                .host
                .iter_items(&value, false)?
                .ok_or_else(|| Error::Type("D must be iterable".into()))?,
        };
        let d_list = values
            .iter()
            .map(|v| super::risch::poly(ctx, v, "rep"))
            .collect::<Result<Vec<_>>>()?;
        let de = ctx.detached(|| {
            DiffExt::from_given(
                ctx.core,
                bela_integrals::risch::Given {
                    d_list,
                    ..Default::default()
                },
            )
        })?;
        Ok(bela_native_integrals_support::diffext::value(Arc::new(Mutex::new(de))))
    },
);
