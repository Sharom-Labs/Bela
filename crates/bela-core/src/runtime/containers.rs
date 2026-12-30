//! SymPy's `Dict` (`sympy.core.containers`) built by the engine: an opaque
//! node whose arguments are its `(key, value)` pairs in canonical order, with
//! the insertion order kept in a private trailing slot.
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use crate::{Context, Expr, Node, Result};
use std::sync::OnceLock;

/// Whether `e` is a `Dict` built by the engine (`dict`), not by a host class.
pub fn is_native_dict(e: &Expr) -> bool {
    matches!(e.node(), Node::Opaque(c, _) if c.def().as_any().is::<NativeDict>())
}

pub fn is_dict(e: &Expr) -> bool {
    matches!(e.node(), Node::Opaque(c, _) if c.name() == "Dict")
}

pub fn dict(c: &Context, pairs: Vec<(Expr, Expr)>) -> Result<Expr> {
    let mut unique: Vec<(Expr, Expr)> = Vec::new();
    let mut places: crate::hash::ExprMap<usize> = Default::default();
    for (k, v) in pairs {
        let place = *places.entry(k.clone()).or_insert(unique.len());
        match unique.get_mut(place) {
            Some(old) => old.1 = v,
            None => unique.push((k, v)),
        }
    }
    let mut pairs = unique
        .into_iter()
        .map(|(k, v)| c.tuple(&[k, v]))
        .collect::<Result<Vec<_>>>()?;
    // Basic.args and equality remain canonical; views retain the input order.
    // The final one-element Tuple is private metadata, not a Dict argument.
    let insertion = c.tuple(&[c.tuple(&pairs)?])?;
    crate::order::ordered(&mut pairs);
    pairs.push(insertion);
    c.opaque(dict_class(), &pairs)
}

/// The same for pairs with different keys that are in the order of `ordered`.
pub(crate) fn dict_of_ordered(c: &Context, mut pairs: Vec<Expr>) -> Result<Expr> {
    pairs.push(c.tuple(&[c.tuple(&pairs)?])?);
    c.opaque(dict_class(), &pairs)
}

/// Dict pairs in insertion order (canonical args for a host-owned Dict).
/// Native Dict's private trailing field is deliberately hidden by Node::args.
pub fn dict_ordered_pairs(e: &Expr) -> &[Expr] {
    match e.node() {
        Node::Opaque(c, raw) if c.def().as_any().is::<NativeDict>() => {
            raw.last().expect("native Dict metadata").args()[0].args()
        }
        _ => e.args(),
    }
}

pub struct NativeDict;
impl OpaqueDef for NativeDict {
    fn eq_key(&self, c: &Context, args: &[Expr]) -> Option<Expr> {
        // Interning supplies raw storage; equality-class lookup supplies
        // public args. Only raw storage has the one-element metadata Tuple.
        let pairs = if args.last().is_some_and(|a| a.args().len() == 1) {
            &args[..args.len() - 1]
        } else {
            args
        };
        c.tuple(pairs).ok()
    }
    fn rebuild(&self, c: &Context, args: &[Expr]) -> Option<Expr> {
        let pairs = args
            .iter()
            .map(|pair| {
                let [key, value] = pair.args() else {
                    return None;
                };
                Some((key.clone(), value.clone()))
            })
            .collect::<Option<Vec<_>>>()?;
        dict(c, pairs).ok()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    /// SymPy's `_print_dict`: the keys sorted by `default_sort_key`.
    fn str(&self, e: &Expr) -> Option<String> {
        let mut pairs = e.args().to_vec();
        pairs.sort_by_cached_key(|p| crate::order::sort_key(&p.args()[0]));
        Some(format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|p| format!(
                    "{}: {}",
                    crate::display::to_str(&p.args()[0]),
                    crate::display::to_str(&p.args()[1])
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}
fn dict_class() -> &'static OpaqueClass {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "Dict".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Basic,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::STR | hooks::KEYED | hooks::REBUILD,
            },
            Box::new(NativeDict),
        )
        .expect("native containers have no assumptions")
    })
}
