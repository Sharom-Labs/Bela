//! Descriptor-selected storage for native free groups and raw tuple words.
//! Wrapping retains the existing Arc: no data copy or extra allocation.
use super::{FreeGroupValue, FreeWordValue, hash_value, intern, native_word_length};
use crate::payload::{
    Attempt, CapabilitySpec, CompareOp, Exposure, Payload, PayloadSpec, PayloadType, Render,
    ValueProtocols,
};
use crate::{Result, Value};
use bela_core::Error;
use std::sync::Arc;

fn group(p: &Payload) -> &FreeGroupValue {
    GROUP.borrow(p).expect("free-group descriptor/token pair")
}
fn word(p: &Payload) -> &FreeWordValue {
    WORD.borrow(p).expect("free-word descriptor/token pair")
}
fn group_arc(p: &Payload) -> Arc<FreeGroupValue> {
    GROUP
        .retain(&Value::Payload(p.clone()))
        .expect("free-group token")
}
fn group_hash(g: &FreeGroupValue) -> Result<i64> {
    if g.alias_index("_hash").is_some() {
        return Err(Error::Type("__hash__ method should return an integer".into()).into());
    }
    Ok(g.hash)
}
fn word_hash(w: &FreeWordValue) -> Result<i64> {
    Ok(bela_core::pyset::tuple_hash_values([
        group_hash(&w.group)?,
        hash_value(&Value::Tuple(w.array_form.clone()))?,
    ]))
}
fn group_text(p: &Payload, _: Render) -> Result<String> {
    group_arc(p).py_repr()
}
fn word_text(p: &Payload, _: Render) -> Result<String> {
    word(p).py_repr()
}
fn comparison(equal: bool, op: CompareOp) -> Attempt<Value> {
    match op {
        CompareOp::Eq => Attempt::Handled(Value::Bool(equal)),
        CompareOp::Ne => Attempt::Handled(Value::Bool(!equal)),
        _ => Attempt::Declined,
    }
}

static GROUP_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "FreeGroup",
    class: |_| None,
    identity: |p| Some(group(p) as *const FreeGroupValue as usize),
    c_kind: |_| 20,
    render: |p, _, mode| group_text(p, mode),
    to_expr: |_, _| Err(Error::SympifyType("FreeGroup").into()),
    truth: Some(|p, _| Ok(group(p).runtime_length()? != 0)),
    hash: Some(|p, _| group_hash(group(p))),
    compare: Some(|p, _, other, op| {
        Ok(comparison(
            GROUP
                .get(other)
                .is_some_and(|other| std::ptr::eq(group(p), other)),
            op,
        ))
    }),
    binary: None,
    unary: None,
    len: Some(|p, _| group(p).runtime_length()),
    item: None,
    iter: None,
    get_attr: Some(|p, _, name| {
        Ok(match name {
            "symbols" => Attempt::Handled(group(p).symbols.clone()),
            "generators" => Attempt::Handled(group_arc(p).runtime_generators()),
            _ => Attempt::Declined,
        })
    }),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};
static WORD_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: bela_native_base::payload::ValueFlags::EMPTY,
    type_name: |_| "FreeGroupElement",
    class: |_| None,
    // Generator objects are canonical parent slots even when freshly wrapped.
    // A retained symbol slot is a unique live allocation address, not a hash.
    identity: |p| {
        let w = word(p);
        Some(match w.generator_index {
            Some(index) => w.group.symbol_items.as_ptr().wrapping_add(index) as usize,
            None => w as *const FreeWordValue as usize,
        })
    },
    c_kind: |_| 21,
    render: |p, _, mode| word_text(p, mode),
    to_expr: |_, _| Err(Error::SympifyType("FreeGroupElement").into()),
    truth: Some(|p, _| Ok(native_word_length(word(p))? != 0)),
    hash: Some(|p, _| word_hash(word(p))),
    compare: Some(|p, _, other, op| {
        let w = word(p);
        let equal = WORD.get(other).is_some_and(|other| {
            Arc::ptr_eq(&w.group, &other.group)
                && w.array_form.len() == other.array_form.len()
                && w.array_form
                    .iter()
                    .zip(&other.array_form)
                    .all(|(a, b)| crate::object::key::equal(a, b))
        });
        Ok(comparison(equal, op))
    }),
    binary: None,
    unary: None,
    len: Some(|p, _| native_word_length(word(p))),
    item: None,
    iter: Some(|p, _| {
        let mut items = word(p).array_form.clone().into_iter();
        Ok(Value::iter(move || Ok(items.next())))
    }),
    get_attr: Some(|p, _, name| {
        let w = word(p);
        Ok(match name {
            "group" => Attempt::Handled(GROUP.value(w.group.clone())),
            "array_form" => Attempt::Handled(Value::Tuple(w.array_form.clone())),
            _ => match crate::method_dispatch::operation(&format!("FreeGroupElement.{name}")) {
                Some(op) => Attempt::Handled(crate::object::callable::bound(
                    Value::Payload(p.clone()),
                    op,
                )),
                None => Attempt::Declined,
            },
        })
    }),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

pub static GROUP: PayloadType<FreeGroupValue> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: None,
    legacy_type_name: |_| Some("FreeGroup"),
    key: "combinatorics.free_groups.FreeGroup",
    exposure: Exposure::Public,
    protocols: &GROUP_PROTOCOLS,
    legacy_render: group_text,
    debug: |p, f| {
        f.debug_struct("FreeGroup")
            .field("symbols", &group(p).symbols)
            .finish()
    },
    legacy_expr: |_| None,
    legacy_truth: Some(|p| Ok(group(p).runtime_length()? != 0)),
    context: |_, _| Ok(()),
    // Args::native_only treated the old typed variant as native. Preserve it.
    runtime_free: |_| true,
    trace_unique: |_, _| false,
    clear_unique: None,
});
pub static WORD: PayloadType<FreeWordValue> = PayloadType::new(PayloadSpec {
    legacy_mro: None,
    fallible_conversion: false,
    stream: None,
    legacy_type_name: |_| Some("FreeGroupElement"),
    key: "combinatorics.free_groups.FreeGroupElement",
    exposure: Exposure::Public,
    protocols: &WORD_PROTOCOLS,
    legacy_render: word_text,
    debug: |p, f| {
        f.debug_tuple("FreeGroupElement")
            .field(&word(p).array_form)
            .finish()
    },
    legacy_expr: |_| None,
    legacy_truth: Some(|p| Ok(native_word_length(word(p))? != 0)),
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| false,
    clear_unique: None,
});

/// A native factory is ownership/cache policy, never mathematical dispatch.
pub static GROUP_FACTORY: CapabilitySpec = CapabilitySpec {
    key: "combinatorics.free_groups.native_factory",
    native: |_, value, arguments| {
        let Some(group) = GROUP.retain(value) else {
            return Ok(Attempt::Declined);
        };
        if !matches!(arguments.first(), Some(Value::Class(name)) if &**name == "FreeGroup") {
            return Err(Error::Unsupported("constructing a host free-group class".into()).into());
        }
        intern(group).map(Attempt::Handled)
    },
};
pub static WORD_TEST: CapabilitySpec = CapabilitySpec {
    key: "combinatorics.free_groups.word_identity",
    native: |_, value, _| Ok(Attempt::Handled(Value::Bool(WORD.get(value).is_some()))),
};
