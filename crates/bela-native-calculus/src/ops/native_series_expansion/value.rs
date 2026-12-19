use std::sync::Arc;

use bela_core::{Context, Error, Expr};
use bela_series::asymptotic::regime::{Expansion, accuracy::Bounds};

use crate::op::{Ty, posonly};
use crate::payload::{
    Attempt, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
};
use crate::{Op, Result, Value};

use super::regions::dyadic;

pub struct SeriesExpansion {
    pub(super) expansion: Expansion,
    pub(super) over: Value,
    digits: Option<u32>,
    tolerance: Option<Expr>,
}

pub fn pack(
    c: &Context,
    e: Expansion,
    over: Value,
    bounds: Option<Bounds>,
    bits: u32,
) -> Result<Value> {
    let digits = bounds
        .as_ref()
        .and_then(|b| b.relative.as_ref())
        .and_then(|b| {
            // Report a lower bound on the number of digits, capped for
            // practical output even when the residual is exact zero.
            if b.is_zero() {
                return Some(super::MAX_DIGITS);
            }
            let mut low = 0;
            let mut high = super::MAX_DIGITS + 1;
            while low + 1 < high {
                let mid = (low + high) / 2;
                let lower = super::decimal_target(mid, bits).ok()?.bounds().ok()?.0;
                if !b.compare(&lower).ok()?.is_gt() {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            Some(low)
        });
    let tolerance = bounds.map(|b| dyadic(c, &b.absolute)).transpose()?;
    Ok(SERIES.value(Arc::new(SeriesExpansion {
        expansion: e,
        over,
        digits,
        tolerance,
    })))
}

pub fn describe(v: &Value) -> Result<String> {
    let s = SERIES.get(v).expect("series result");
    let tolerance = s
        .tolerance
        .as_ref()
        .map_or_else(|| "uncertified".to_owned(), ToString::to_string);
    let digits = s
        .digits
        .map_or_else(String::new, |n| format!(", {n} relative digits"));
    Ok(format!(
        "degree {}, absolute bound {tolerance}{digits}, over {}",
        s.expansion.up_to,
        s.over.py_str()?
    ))
}

fn series(p: &Payload) -> &SeriesExpansion {
    SERIES.borrow(p).expect("series descriptor")
}

fn render(p: &Payload, _: Render) -> Result<String> {
    let s = series(p);
    let terms = bela_core::display::to_str(&s.expansion.terms);
    Ok(match &s.expansion.big_o {
        Some(o) => format!("{terms} + {}", bela_core::display::to_str(o)),
        None => terms,
    })
}

static PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |_| "SeriesExpansion",
    class: |_| None,
    identity: |p| Some(series(p) as *const SeriesExpansion as usize),
    c_kind: |_| 185,
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|p, c, name| {
        let s = series(p);
        Ok(Attempt::Handled(match name {
            "big_o" => s.expansion.big_o.clone().map_or(Value::None, Value::Expr),
            "up_to" => Value::int_u64(s.expansion.up_to as u64),
            "radius_of_convergence" => Value::Expr(s.expansion.radius(c.core)?),
            "over" => s.over.clone(),
            "digits" => s.digits.map_or(Value::None, |n| Value::int(i64::from(n))),
            "tolerance" => s.tolerance.clone().map_or(Value::None, Value::Expr),
            _ => return Ok(Attempt::Declined),
        }))
    }),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static SERIES: PayloadType<SeriesExpansion> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    key: "native.SeriesExpansion",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |_, f| f.write_str("SeriesExpansion"),
    legacy_expr: |_| None,
    legacy_truth: None,
    context: |p, c| Ok(c.check(&series(p).expansion.terms)?),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
    stream: None,
    legacy_type_name: |_| Some("SeriesExpansion"),
});

pub static WITHOUT_BIG_O: Op = Op::method(
    "SeriesExpansion.without_big_o",
    "sympy_bela.ext.native.SeriesExpansion.without_big_o",
    "SeriesExpansion",
    &[posonly("self", Ty::Any)],
    Ty::Basic,
    |_, a| {
        Ok(Value::Expr(
            SERIES
                .get(&a.value(0))
                .ok_or_else(|| Error::Type("without_big_o expects a SeriesExpansion".into()))?
                .expansion
                .terms
                .clone(),
        ))
    },
);
