//! Arithmetic kind selection and immutable native views of kernel kinds.
use std::sync::{Mutex, OnceLock};
use bela_core::{Error, Expr};
use bela_core::kind::{self, Kind};
use crate::op::{Ty, pos};
use crate::protocols::Protocols;
use crate::shared::{Shared, SharedObject};
use crate::{Ctx, Op, Result, Value};

#[inline]
pub fn common_kind<K, E, R, I>(
    make: impl FnOnce() -> std::result::Result<I, E>,
    mut equal: impl FnMut(&K, &K) -> std::result::Result<bool, E>,
    finish: impl FnOnce(Option<K>) -> std::result::Result<R, E>,
) -> std::result::Result<R, E>
where I: Iterator<Item = std::result::Result<K, E>> {
    let mut kind = None;
    let mut kinds = make()?;
    while let Some(k) = kinds.next() {
        let k = k?;
        match &kind {
            None => kind = Some(k),
            Some(previous) if equal(previous, &k)? => {},
            Some(_) => return finish(None),
        }
    }
    drop(kinds);
    finish(kind)
}

#[inline]
pub fn power_kind<K, E>(exponent: &K, number: &K,
    same: impl FnOnce(&K, &K) -> bool,
    base: impl FnOnce() -> std::result::Result<K, E>) -> std::result::Result<Option<K>, E> {
    if same(exponent, number) { Ok(Some(base()?)) } else { Ok(None) }
}

pub struct NativeKind(pub Kind);

fn repr(kind: &Kind) -> String {
    match kind {
        Kind::Undefined => "UndefinedKind".into(), Kind::Number => "NumberKind".into(),
        Kind::Boolean => "BooleanKind".into(), Kind::Matrix => "MatrixKind(NumberKind)".into(),
        Kind::Ket => "KetKind".into(), Kind::Bra => "BraKind".into(), Kind::Operator => "OperatorKind".into(),
        Kind::Set(None) => "SetKind()".into(), Kind::Set(Some(k)) => format!("SetKind({})", repr(k)),
        Kind::Tuple(kinds) => {
            let mut fields = kinds.iter().map(repr).collect::<Vec<_>>().join(", ");
            if kinds.len() == 1 { fields.push(','); }
            format!("TupleKind({fields})")
        }
    }
}

pub fn decode(object: &SharedObject) -> Result<Option<Kind>> {
    object.typed::<NativeKind>().map(|value| {
        let value = value.lock().map_err(|_| Error::Runtime("kind state lock poisoned".into()))?;
        Ok(value.0.clone())
    }).transpose()
}

static PROTOCOLS: Protocols = Protocols {
    name: "slim_co1_kind",
    repr: Some(|object, _| Ok(repr(&decode(object)?.expect("native kind")))),
    get_attr: Some(|object, _, name| {
        let k = decode(object)?.expect("native kind");
        Ok(match (name, k) {
            ("element_kind", Kind::Matrix) => Some(value(Kind::Number)?),
            ("element_kind", Kind::Set(k)) => Some(k.map(|k| value(*k)).transpose()?.unwrap_or(Value::None)),
            ("element_kind", Kind::Tuple(kinds)) => Some(Value::Tuple(kinds.into_iter().map(value).collect::<Result<_>>()?)),
            _ => None,
        })
    }),
    ..Protocols::EMPTY
};

pub fn value(kind: Kind) -> Result<Value> {
    static CACHE: OnceLock<Mutex<Vec<(Kind, SharedObject)>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(|| Mutex::new(Vec::new())).lock()
        .map_err(|_| Error::Runtime("kind cache lock poisoned".into()))?;
    if let Some((_, object)) = cache.iter().find(|(k, _)| *k == kind) { return Ok(Value::Shared(object.clone())); }
    let class = match kind {
        Kind::Undefined => "_UndefinedKind", Kind::Number => "_NumberKind", Kind::Boolean => "_BooleanKind",
        Kind::Matrix => "MatrixKind", Kind::Tuple(_) => "TupleKind", Kind::Set(_) => "SetKind",
        Kind::Ket => "_KetKind", Kind::Bra => "_BraKind", Kind::Operator => "_OperatorKind",
    };
    let object = Shared::with_protocols(class, &PROTOCOLS, NativeKind(kind.clone())).object();
    cache.push((kind, object.clone()));
    Ok(Value::Shared(object))
}

fn global(c: &Ctx<'_>, name: &str, kind: Kind) -> Result<Value> {
    c.host.module_value("sympy_bela.kind", name, value(kind)?)
}

fn native(c: &Ctx<'_>, input: &Value) -> Result<Option<Expr>> {
    if c.host.exports_containers() { Ok(None) }
    else { Ok(c.host.basic_expr(input)?.filter(|e| !e.has_opaque())) }
}

pub static ADD_KIND: Op = Op::function(
    "Add.kind", "sympy.core.add.Add.kind", &[pos("e", Ty::Any)], Ty::Any,
    |c, a| {
        let e = a.value(0);
        if let Some(e) = native(c, &e)? {
            let args = bela_core::order::sympy_args(&e);
            return common_kind(|| Ok(args.iter().map(|a| Ok(kind::kind(a)))),
                |a, b| Ok(a == b), |kind| value(kind.unwrap_or(Kind::Undefined)));
        }
        common_kind(|| {
            let args = c.host.get_attr(&e, "args")?;
            let iterator = c.host.iterator(&args)?;
            Ok(std::iter::from_fn(move || match c.host.next_object(&iterator) {
                Ok(Some(term)) => Some(c.host.get_attr(&term, "kind")),
                Ok(None) => None, Err(e) => Some(Err(e)),
            }))
        }, |a, b| c.host.eq(a, b), |kind| match kind {
            Some(k) => Ok(k), None => global(c, "UndefinedKind", Kind::Undefined),
        })
    },
).borrow_objects();
pub static MUL_KIND: Op = Op::function(
    "Mul.kind", "sympy.core.mul.Mul.kind", &[pos("e", Ty::Any)], Ty::Any,
    |c, a| {
        let e = a.value(0);
        if let Some(expr) = native(c, &e)?
            && matches!(expr.node(), bela_core::Node::Mul(_))
        { return value(kind::kind(&expr)); }
        let args = c.host.get_attr(&e, "args")?;
        let iterator = c.host.iterator(&args)?;
        let mut kinds = Vec::new();
        while let Some(term) = c.host.next_object(&iterator)? { kinds.push(c.host.get_attr(&term, "kind")?); }
        let dispatcher = c.host.get_attr(&e, "_kind_dispatcher")?;
        c.host.call(&dispatcher, kinds)
    },
).borrow_objects();
pub static POW_KIND: Op = Op::function(
    "Pow.kind", "sympy.core.power.Pow.kind", &[pos("e", Ty::Any)], Ty::Any,
    |c, a| {
        let e = a.value(0);
        if let Some(expr) = native(c, &e)? {
            let args = bela_core::order::sympy_args(&expr);
            let [base, exponent, ..] = args.as_slice() else { return Err(Error::Type("not a power".into()).into()); };
            return value(if kind::kind(exponent) == Kind::Number { kind::kind(base) } else { Kind::Undefined });
        }
        let base = c.host.get_attr(&e, "base")?;
        let exp = c.host.get_attr(&e, "exp")?;
        let exponent = c.host.get_attr(&exp, "kind")?;
        let number = global(c, "NumberKind", Kind::Number)?;
        match power_kind(&exponent, &number, |a, b| c.host.same_object(a, b), || c.host.get_attr(&base, "kind"))? {
            Some(kind) => Ok(kind), None => global(c, "UndefinedKind", Kind::Undefined),
        }
    },
).borrow_objects();

crate::register_ops! { ADD_KIND, MUL_KIND, POW_KIND }
