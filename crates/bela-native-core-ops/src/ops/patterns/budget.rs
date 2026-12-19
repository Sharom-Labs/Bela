//! `budget=`: how much an operation that can run long may do. A number of
//! work units (machine-independent, reproducible), a `datetime.timedelta`
//! of wall-clock time, or `{"work": n, "time": timedelta}` for both; the
//! operation stops at whichever runs out first. Design:
//! docs/design/native-api-and-dialects.md, "Budgets".

use std::time::Duration;

use bela_core::Error;

use super::hooks::DEFAULT_WORK;
use crate::context::Items;
use crate::{Ctx, Result, Value};

/// A decoded `budget=`; both parts None when no budget was given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Budget {
    pub work: Option<u64>,
    pub time: Option<Duration>,
}

impl Budget {
    /// Whether a budget was given.
    pub fn given(&self) -> bool {
        self.work.is_some() || self.time.is_some()
    }

    /// The pattern engine's allowance: the work given (unlimited with only
    /// a time limit), or the default work when no budget was given.
    pub fn engine(&self) -> bela_patterns::Budget {
        let work = match (self.work, self.time) {
            (Some(w), _) => w,
            (None, Some(_)) => u64::MAX,
            (None, None) => DEFAULT_WORK,
        };
        bela_patterns::Budget::with_time(work, self.time)
    }
}

const SHAPE: &str = "budget= takes a number of work units, a datetime.timedelta, or {\"work\": n, \"time\": timedelta}";

fn work(c: &Ctx<'_>, v: &Value) -> Result<u64> {
    if !matches!(v, Value::Int(_) | Value::Expr(_)) {
        return Err(Error::Type(SHAPE.into()).into());
    }
    u64::try_from(c.index(v, "budget")?).map_err(|_| {
        Error::InvalidArgument("a work budget must be a nonnegative integer".into()).into()
    })
}

fn time(c: &Ctx<'_>, v: &Value) -> Result<Option<Duration>> {
    if c.host.type_name(v) != "timedelta" {
        return Ok(None);
    }
    let seconds = c
        .host
        .call_method(v, "total_seconds", Vec::new(), Vec::new())?;
    let seconds = c.host.float(&seconds)?;
    Duration::try_from_secs_f64(seconds).map(Some).map_err(|_| {
        Error::InvalidArgument("a time budget must be a finite, nonnegative timedelta".into())
            .into()
    })
}

/// Decode `budget=`.
pub fn budget(c: &Ctx<'_>, v: &Value) -> Result<Budget> {
    match v {
        Value::None => return Ok(Budget::default()),
        Value::Bool(_) => return Err(Error::Type(SHAPE.into()).into()),
        Value::Int(_) | Value::Expr(_) => {
            return Ok(Budget {
                work: Some(work(c, v)?),
                time: None,
            });
        }
        _ => {}
    }
    if let Some(t) = time(c, v)? {
        return Ok(Budget {
            work: None,
            time: Some(t),
        });
    }
    let items = match v {
        Value::Dict(items) => items.clone(),
        Value::Foreign(_) => match c.items(v)? {
            Some(Items::Mapping(items)) => items,
            _ => return Err(Error::Type(SHAPE.into()).into()),
        },
        _ => return Err(Error::Type(SHAPE.into()).into()),
    };
    let mut out = Budget::default();
    for (key, value) in items {
        match c.string_value(&key).as_deref() {
            Some("work") => out.work = Some(work(c, &value)?),
            Some("time") => {
                out.time = Some(time(c, &value)?.ok_or_else(|| {
                    Error::Type("budget[\"time\"] must be a datetime.timedelta".into())
                })?)
            }
            _ => {
                return Err(Error::InvalidArgument(
                    "a budget dict has only the keys \"work\" and \"time\"".into(),
                )
                .into());
            }
        }
    }
    Ok(out)
}
