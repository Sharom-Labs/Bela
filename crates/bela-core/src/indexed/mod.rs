//! SymPy's indexed expression family (`sympy.tensor.indexed`: `Idx`,
//! `IndexedBase`, `Indexed`), implemented through the native opaque
//! extension interface (not Python callbacks). Identity and structural readers
//! stay in the kernel because stats, polys, codegen and series share them.
//! `index_methods` is the neutral contract for tensor-owned contraction analysis.
//!
//! Semantics ported from SymPy 1.14 tensor/indexed.py and index_methods.py.
//! Copyright (c) 2006-2023 SymPy Development Team. BSD-3-Clause;
//! see LICENSE-SYMPY in this directory.
pub mod index_methods;
pub mod integration;

use crate::assume::{Fact, ask};
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use crate::{Context, Error, Expr, Node, Result};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Idx,
    Base,
    Indexed,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Idx => "Idx",
            Self::Base => "IndexedBase",
            Self::Indexed => "Indexed",
        }
    }
}
struct Definition {
    kind: Kind,
}
type Classes = Vec<(Kind, Vec<(Fact, bool)>, OpaqueClass)>;
static CLASSES: OnceLock<Mutex<Classes>> = OnceLock::new();
fn class(kind: Kind, facts: &[(Fact, bool)]) -> Result<OpaqueClass> {
    let mut cache = CLASSES
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .unwrap();
    if let Some((_, _, c)) = cache.iter().find(|(k, f, _)| *k == kind && f == facts) {
        return Ok(c.clone());
    }
    let c = OpaqueClass::new(
        ClassSpec {
            name: kind.name().into(),
            class_key: (5, 0),
            kind: OpaqueKind::AtomicExpr,
            precedence: None,
            given: facts.to_vec(),
            fact_hooks: 0,
            hooks: hooks::REBUILD
                | hooks::DERIVATIVE
                | hooks::FREE_SYMBOLS
                | hooks::STR
                | hooks::REPR
                | if kind != Kind::Base {
                    hooks::DIFF_WRT
                } else {
                    0
                },
        },
        Box::new(Definition { kind }),
    )?;
    cache.push((kind, facts.to_vec(), c.clone()));
    Ok(c)
}
pub fn class_kind(c: &OpaqueClass) -> Option<Kind> {
    c.def()
        .as_any()
        .downcast_ref::<Definition>()
        .map(|d| d.kind)
}
pub fn kind(e: &Expr) -> Option<Kind> {
    match e.node() {
        Node::Opaque(c, _) => class_kind(c),
        _ => None,
    }
}
pub fn facts(e: &Expr) -> Vec<(Fact, bool)> {
    match e.node() {
        Node::Symbol(s) => s.assumptions().to_vec(),
        Node::Opaque(c, _) => c.assumptions().to_vec(),
        _ => vec![],
    }
}
fn normalized(mut facts: Vec<(Fact, bool)>) -> Result<Vec<(Fact, bool)>> {
    if !facts.iter().any(|(f, _)| *f == Fact::Commutative) {
        facts.push((Fact::Commutative, true));
    }
    let mut f = crate::assume::class_closure(&facts)?;
    f.sort_by_key(|(f, _)| *f as u32);
    Ok(f)
}
pub fn construct(
    ctx: &Context,
    k: Kind,
    mut args: Vec<Expr>,
    given: Vec<(Fact, bool)>,
) -> Result<Expr> {
    if args.is_empty() {
        return Err(if k == Kind::Indexed {
            Error::TensorIndex("Indexed needs at least one index.".into())
        } else {
            Error::Type(format!("{} requires a label", k.name()))
        });
    }
    let facts = match k {
        Kind::Idx => {
            let label = &args[0];
            if matches!(label.node(), Node::Number(_)) {
                if ask(label, Fact::Integer) != Some(true) {
                    return Err(Error::Type("Index is not an integer number.".into()));
                }
                return Ok(label.clone());
            }
            if ask(label, Fact::Integer) != Some(true) {
                return Err(Error::Type("Idx object requires an integer label.".into()));
            }
            if args.len() > 1 {
                let r = &args[1];
                if matches!(r.node(), Node::Compound(crate::Compound::Tuple, _)) {
                    if r.args().len() != 2 {
                        return Err(Error::InvalidArgument(format!(
                            "\nIdx range tuple must have length 2, but got {}",
                            r.args().len()
                        )));
                    }
                    for b in r.args() {
                        if ask(b, Fact::Integer) == Some(false) && !infinite(b) {
                            return Err(Error::Type("Idx object requires integer bounds.".into()));
                        }
                    }
                } else {
                    if !matches!(r.node(), Node::Special(crate::Special::Infinity))
                        && ask(r, Fact::Integer) == Some(false)
                    {
                        return Err(Error::Type(
                            "Idx object requires an integer dimension.".into(),
                        ));
                    }
                    args[1] = ctx.tuple(&[ctx.integer(0), ctx.sub(r, &ctx.integer(1))?])?;
                }
            }
            normalized(vec![
                (Fact::Integer, true),
                (Fact::Finite, true),
                (Fact::Real, true),
            ])?
        }
        Kind::Base => {
            if array_like(&args[0]) || user_protocol(&args[0]).is_some_and(|p| p.iterable(&args[0]))
            {
                return Ok(args[0].clone());
            }
            let mut f = facts(&args[0]);
            for (key, value) in given {
                f.retain(|(k, _)| *k != key);
                f.push((key, value));
            }
            normalized(f)?
        }
        Kind::Indexed => {
            if args.len() < 2 {
                return Err(Error::TensorIndex(
                    "Indexed needs at least one index.".into(),
                ));
            }
            if matches!(args[0].node(), Node::Symbol(_)) {
                args[0] = construct(ctx, Kind::Base, vec![args[0].clone()], vec![])?;
            }
            if kind(&args[0]) != Some(Kind::Base) {
                if let Some(r) = concrete_getitem(&args[0], &args[1..])? {
                    return Ok(r);
                }
                // A joint random symbol has `__getitem__` (its components).
                let joint = crate::ext::head(&args[0])
                    .is_some_and(|h| crate::ext::family(h.family).has_getitem(h));
                if !array_like(&args[0])
                    && !joint
                    && !crate::matrix_node::is_matrix(&args[0])
                    && !user_protocol(&args[0]).is_some_and(|p| p.has_getitem(&args[0]))
                {
                    return Err(Error::Type("\nThe base can only be replaced with a string, Symbol, IndexedBase or an\nobject with a method for getting items (i.e. an object with a\n`__getitem__` method).".into()));
                }
            }
            normalized(facts(&args[0]))?
        }
    };
    ctx.opaque(&class(k, &facts)?, &args)
}
fn infinite(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(crate::Special::Infinity | crate::Special::NegativeInfinity)
    )
}
pub fn bounds(e: &Expr) -> Option<(Option<Expr>, Option<Expr>)> {
    if kind(e) != Some(Kind::Idx) {
        return None;
    }
    Some(if e.args().len() > 1 {
        (
            Some(e.args()[1].args()[0].clone()),
            Some(e.args()[1].args()[1].clone()),
        )
    } else {
        (None, None)
    })
}
pub fn shape(e: &Expr) -> Result<Option<Expr>> {
    let a = e.args();
    if kind(e) == Some(Kind::Base) {
        return Ok(a.get(1).cloned());
    }
    if matches!(e.node(),Node::Opaque(c,_) if c.name()=="ImmutableDenseNDimArray") {
        return Ok(a.get(1).cloned());
    }
    if crate::matrix_node::is_matrix(e) {
        let (r, c) = crate::shape::matrix_shape(e)?;
        return Ok(Some(e.context().tuple(&[r, c])?));
    }
    if kind(e) != Some(Kind::Indexed) {
        return Ok(None);
    }
    if matches!(
        a[0].node(),
        Node::Compound(crate::Compound::Tuple | crate::Compound::Range, _)
    ) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'shape'",
            crate::order::class_name(&a[0])
        )));
    }
    if let Some(s) = shape(&a[0])? {
        if !s.args().is_empty() {
            return Ok(Some(s));
        }
    }
    let ctx = e.context();
    let mut dims = vec![];
    for i in &a[1..] {
        let Some((Some(l), Some(u))) = bounds(i) else {
            return Err(Error::TensorIndex(format!(
                "\nRange is not defined for all indices in: {e}"
            )));
        };
        dims.push(ctx.add([ctx.sub(&u, &l)?, ctx.integer(1)])?);
    }
    Ok(Some(ctx.tuple(&dims)?))
}
pub fn check_rank(base: &Expr, n: usize) -> Result<()> {
    if let Some(s) = shape(base)? {
        if !s.args().is_empty() && s.args().len() != n {
            return Err(Error::TensorIndex("Rank mismatch.".into()));
        }
    }
    Ok(())
}
impl OpaqueDef for Definition {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn rebuild(&self, ctx: &Context, args: &[Expr]) -> Option<Expr> {
        match construct(ctx, self.kind, args.to_vec(), vec![]) {
            Ok(e) => Some(e),
            Err(e) => {
                crate::build::defer_error(e);
                None
            }
        }
    }
    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        if self.kind == Kind::Idx {
            return Some(vec![e.clone()]);
        }
        let ctx = e.context();
        let mut s = ctx.free_symbols(&e.args()[0]);
        if self.kind == Kind::Indexed {
            if !s.is_empty() {
                s.insert(e.clone());
            }
            for i in &e.args()[1..] {
                s.extend(ctx.free_symbols(i));
            }
        } else {
            for i in &e.args()[1..] {
                s.extend(ctx.free_symbols(i));
            }
        }
        Some(s.into_iter().collect())
    }
    fn derivative(&self, e: &Expr, wrt: &Expr) -> Option<Expr> {
        let ctx = e.context();
        let result = (|| -> Result<Expr> {
            if self.kind == Kind::Indexed
                && kind(wrt) == Some(Kind::Indexed)
                && e.args()[0] == wrt.args()[0]
            {
                if e.args().len() != wrt.args().len() {
                    return Err(Error::TensorIndex(format!(
                        "Different # of indices: d({e})/d({wrt})"
                    )));
                }
                let ds = e.args()[1..]
                    .iter()
                    .zip(&wrt.args()[1..])
                    .map(|(a, b)| ctx.kronecker_delta(a, b, None))
                    .collect::<Result<Vec<_>>>()?;
                return ctx.mul(ds);
            }
            if self.kind == Kind::Indexed
                && matches!(e.args()[0].node(),Node::Opaque(c,_) if c.name()=="ImmutableDenseNDimArray")
            {
                let b = &e.args()[0];
                let mut flat = vec![];
                for f in b.args()[0].args() {
                    flat.push(ctx.derivative(f, &[(wrt.clone(), ctx.integer(1))], true)?);
                }
                let derived =
                    ctx.rebuild(b.node(), vec![ctx.tuple(&flat)?, b.args()[1].clone()])?;
                let mut args = vec![derived];
                args.extend_from_slice(&e.args()[1..]);
                return construct(&ctx, Kind::Indexed, args, vec![]);
            }
            if self.kind == Kind::Indexed
                && e.args()[1..].iter().any(|i| {
                    crate::traverse::post_order(std::slice::from_ref(i))
                        .into_iter()
                        .any(|x| &x == wrt)
                })
            {
                return Ok(ctx.nan());
            }
            Ok(ctx.integer(if e == wrt { 1 } else { 0 }))
        })();
        match result {
            Ok(e) => Some(e),
            Err(e) => {
                crate::build::defer_error(e);
                None
            }
        }
    }
    fn repr(&self, e: &Expr) -> Option<String> {
        Some(format!(
            "{}({})",
            self.kind.name(),
            e.args()
                .iter()
                .map(crate::display::srepr)
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
    fn str(&self, e: &Expr) -> Option<String> {
        Some(if self.kind == Kind::Indexed {
            format!(
                "{}[{}]",
                e.args()[0],
                e.args()[1..]
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            e.args()[0].to_string()
        })
    }
}

/// Bound-aware `_eval_is_ge` multimethod for Idx and numerical operands.
pub fn is_ge(lhs: &Expr, rhs: &Expr) -> Option<bool> {
    let c = lhs.context();
    match (bounds(lhs), bounds(rhs)) {
        (Some((lo, hi)), other) if other.is_some() || matches!(rhs.node(), Node::Number(_)) => {
            let (rl, rh) = other.unwrap_or((None, None));
            if let Some(l) = lo {
                if c.is_ge(&l, rh.as_ref().unwrap_or(rhs)) == Some(true) {
                    return Some(true);
                }
            }
            if let Some(h) = hi {
                if c.is_lt(&h, rl.as_ref().unwrap_or(rhs)) == Some(true) {
                    return Some(false);
                }
            }
            None
        }
        (None, Some((lo, hi))) if matches!(lhs.node(), Node::Number(_)) => {
            if let Some(h) = hi {
                if c.is_le(&h, lhs) == Some(true) {
                    return Some(true);
                }
            }
            if let Some(l) = lo {
                if c.is_gt(&l, lhs) == Some(true) {
                    return Some(false);
                }
            }
            None
        }
        _ => None,
    }
}

/// Whether `e` is an explicit N-dimensional array (an
/// `ImmutableDenseNDimArray` or `ImmutableSparseNDimArray` with its data and
/// shape).
pub fn is_explicit_array(e: &Expr) -> bool {
    matches!(e.node(), Node::Opaque(c, a) if matches!(c.name(), "ImmutableDenseNDimArray" | "ImmutableSparseNDimArray") && a.len() == 2)
}

/// `base[indices]` of an explicit array (see [`is_explicit_array`]) with
/// concrete integer indices; `Ok(None)` when an index is not one. Registered
/// by the subsystem that owns array storage (`tensor`), which builds every
/// native array.
pub type ArrayElement = fn(&Expr, &[Expr]) -> Result<Option<Expr>>;

static ARRAY_ELEMENT: OnceLock<ArrayElement> = OnceLock::new();

/// Register [`ArrayElement`] (the first registration wins).
pub fn register_array_element(f: ArrayElement) {
    let _ = ARRAY_ELEMENT.set(f);
}

fn array_like(e: &Expr) -> bool {
    crate::matrix_node::is_explicit(e)
        || matches!(
            e.node(),
            Node::Compound(crate::Compound::Range | crate::Compound::Tuple, _)
        )
        || is_explicit_array(e)
        || matches!(e.node(),Node::Opaque(c,_) if c.name()=="Dict")
}
fn concrete_getitem(base: &Expr, indices: &[Expr]) -> Result<Option<Expr>> {
    if crate::matrix_node::is_explicit(base) && indices.iter().all(crate::assume::is_number) {
        if indices.len() > 1 {
            return Err(Error::Type(
                "'list' object cannot be interpreted as an integer".into(),
            ));
        }
        return crate::ext::operations::of(base)
            .and_then(|f| f.getitem_flat(base, &indices[0]))
            .unwrap_or_else(|| crate::matrix_node::getitem_flat(base, &indices[0]))
            .map(Some);
    }
    if is_explicit_array(base) {
        let element = ARRAY_ELEMENT.get().ok_or_else(|| {
            crate::ext::required::missing("bela-tensor", "explicit array indexing")
        })?;
        return element(base, indices);
    }
    if indices.iter().all(crate::assume::is_number) {
        if let Some(p) = user_protocol(base) {
            if p.iterable(base) {
                if let Some(r) = p.getitem(base, indices) {
                    return Ok(Some(r));
                }
            }
        }
    }
    if indices.len() != 1 {
        return Ok(None);
    }
    if matches!(base.node(),Node::Opaque(c,_) if c.name()=="Dict") {
        if !indices.iter().all(|i| i.is_number()) {
            return Ok(None);
        }
        for p in base.args() {
            if p.args()[0] == indices[0] {
                return Ok(Some(p.args()[1].clone()));
            }
        }
        return Err(Error::Key(indices[0].to_string()));
    }
    let Some(i) = indices[0]
        .as_number()
        .and_then(|n| n.as_integer())
        .and_then(|i| i.to_i64())
    else {
        return Ok(None);
    };
    match base.node() {
        Node::Compound(crate::Compound::Range, _) => {
            base.context().range_getitem(base, i).map(Some)
        }
        Node::Compound(crate::Compound::Tuple, a) => {
            let j = if i < 0 { a.len() as i64 + i } else { i };
            a.get(j as usize)
                .cloned()
                .map(Some)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))
        }
        _ => Ok(None),
    }
}

pub fn invalid_derivative(v: &Expr) -> Error {
    Error::InvalidArgument(format!("\nCan't calculate derivative wrt {v}."))
}

/// An internal placeholder for the Python None index accepted by Indexed.
/// It is not a scalar, and is unwrapped to None at the public boundary.
struct Null;
impl OpaqueDef for Null {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn str(&self, _e: &Expr) -> Option<String> {
        Some("None".into())
    }
    fn repr(&self, _e: &Expr) -> Option<String> {
        Some("None".into())
    }
    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        crate::build::defer_error(Error::Attribute(
            "'NoneType' object has no attribute 'free_symbols'".into(),
        ));
        Some(vec![])
    }
}
pub fn null(ctx: &Context) -> Expr {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    let c = CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "NoneType".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Basic,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::STR | hooks::REPR | hooks::FREE_SYMBOLS,
            },
            Box::new(Null),
        )
        .expect("no assumptions")
    });
    ctx.opaque(c, &[]).expect("no arguments")
}
pub fn is_null(e: &Expr) -> bool {
    matches!(e.node(),Node::Opaque(c,_) if c.def().as_any().is::<Null>())
}

/// User array protocols are queried by the host, just as user Function hooks
/// are. Built-in indexed, tuple, range, matrix and dense-array semantics above
/// remain native. The host uses the existing callback exception channel.
pub trait ArrayProtocol: Send + Sync {
    fn has_getitem(&self, e: &Expr) -> bool;
    fn iterable(&self, e: &Expr) -> bool;
    fn getitem(&self, e: &Expr, indices: &[Expr]) -> Option<Expr>;
}
static ARRAY_PROTOCOL: OnceLock<Box<dyn ArrayProtocol>> = OnceLock::new();
pub fn register_array_protocol(p: Box<dyn ArrayProtocol>) {
    let _ = ARRAY_PROTOCOL.set(p);
}
fn user_protocol(e: &Expr) -> Option<&dyn ArrayProtocol> {
    if matches!(e.node(), Node::Opaque(..))
        && kind(e).is_none()
        && !is_null(e)
        && !array_like(e)
        && !crate::matrix_node::is_matrix(e)
    {
        ARRAY_PROTOCOL.get().map(|p| p.as_ref())
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
