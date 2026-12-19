//! Independent MD1 selection/text policy on actual retained class identities.
//! This does not replace live dispatcher carriers, descriptor or cache state.
use crate::class_identity::{Class, Identity};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Items, Result, Value};
use bela_core::Error;
use bela_multipledispatch::dispatch;

fn sequence(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    match c.items(value)? {
        Some(Items::Sequence(values)) => Ok(values),
        _ => Err(Error::Type("expected a sequence".into()).into()),
    }
}
fn signature(c: &Ctx<'_>, value: &Value) -> Result<Vec<Class>> {
    sequence(c, value)?
        .iter()
        .map(|value| c.host.class_identity(value))
        .collect()
}
fn signatures(c: &Ctx<'_>, value: &Value) -> Result<Vec<Vec<Class>>> {
    sequence(c, value)?
        .iter()
        .map(|value| signature(c, value))
        .collect()
}
fn indices(values: Vec<usize>) -> Value {
    Value::Tuple(
        values
            .into_iter()
            .map(|value| Value::int(value as i64))
            .collect(),
    )
}
fn strings(c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
    sequence(c, value)?
        .iter()
        .map(|value| c.string(value, "signature"))
        .collect()
}

/// All class-name reads, subclass callbacks and caller string conversion have
/// already happened in source order. This function owns only the text policy.
pub fn warning_text(name: &str, ambiguities: &[Vec<String>], fixes: &[String]) -> String {
    let mut text = format!(
        "\nAmbiguities exist in dispatched function {name}\n\nThe following signatures may result in ambiguous behavior:\n"
    );
    for pair in ambiguities {
        let signatures = pair
            .iter()
            .map(|signature| format!("[{signature}]"))
            .collect::<Vec<_>>();
        text += &format!("\t{}\n", signatures.join(", "));
    }
    text += "\n\nConsider making the following additions:\n\n";
    text + &fixes
        .iter()
        .map(|signature| format!("@dispatch({signature})\ndef {name}(...)"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub static DISTINCT: Op = Op::function(
    "_md1_distinct_indices",
    "sympy_bela._runtime.md1_distinct_indices",
    &[pos("signatures", Ty::Any)],
    Ty::Any,
    |c, args| {
        Ok(indices(dispatch::distinct_indices(
            &signatures(c, &args.value(0))?,
            Identity::same,
        )))
    },
)
.borrow_objects();
pub static EXACT: Op = Op::function(
    "_md1_exact_index",
    "sympy_bela._runtime.md1_exact_index",
    &[pos("signatures", Ty::Any), pos("types", Ty::Any)],
    Ty::Any,
    |c, args| {
        let signatures = signatures(c, &args.value(0))?;
        let types = signature(c, &args.value(1))?;
        Ok(
            dispatch::exact(signatures.iter().map(Vec::as_slice), &types, Identity::same)
                .map_or(Value::None, |index| Value::int(index as i64)),
        )
    },
)
.borrow_objects();
pub static MATCHING: Op = Op::function(
    "_md1_matching",
    "sympy_bela._runtime.md1_matching",
    &[
        pos("signatures", Ty::Any),
        pos("types", Ty::Any),
        pos("first", Ty::Truthy),
    ],
    Ty::Any,
    |c, args| {
        let signatures = signatures(c, &args.value(0))?;
        let types = signature(c, &args.value(1))?;
        let first = args.truthy(c, 2)?;
        let ordered = signatures
            .into_iter()
            .enumerate()
            .map(|(index, signature)| (signature, index));
        Ok(indices(dispatch::matching(
            ordered,
            &types,
            first,
            Identity::is_subclass,
        )?))
    },
)
.borrow_objects();
pub static HOMOGENEOUS: Op = Op::function(
    "_md1_homogeneous",
    "sympy_bela._runtime.md1_homogeneous",
    &[pos("signature", Ty::Any)],
    Ty::Any,
    |c, args| {
        Ok(Value::Bool(dispatch::homogeneous(
            &signature(c, &args.value(0))?,
            Identity::same,
        )))
    },
)
.borrow_objects();
pub static WARNING: Op = Op::function(
    "_md1_warning_text",
    "sympy_bela._runtime.md1_warning_text",
    &[
        pos("name", Ty::Str),
        pos("ambiguities", Ty::Any),
        pos("fixes", Ty::Any),
    ],
    Ty::Str,
    |c, args| {
        let name = c.string(&args.value(0), "name")?;
        let ambiguities = sequence(c, &args.value(1))?
            .iter()
            .map(|value| strings(c, value))
            .collect::<Result<Vec<_>>>()?;
        let fixes = strings(c, &args.value(2))?;
        Ok(Value::str(&warning_text(&name, &ambiguities, &fixes)))
    },
);
crate::register_ops! { DISTINCT, EXACT, MATCHING, HOMOGENEOUS, WARNING, }
