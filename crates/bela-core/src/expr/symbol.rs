//! Symbols (`Symbol`, `Dummy`, `Wild`, `WildFunction`) and their constructors.

use std::cmp::Ordering;
use std::sync::Arc;

use super::dummy_numbers::{auto_dummy_index, dummy_index_hash};
use super::{Compound, Context, Expr, Node};
use crate::hash::{hash_bytes, mix};
use crate::number::Integer;
use crate::symbol_scripts::ScriptedName;

/// A symbol: a name plus assumptions.
///
/// The assumptions are stored as their full deduced closure, sorted by fact,
/// like SymPy's `Symbol._assumptions0`. They are part of the symbol's
/// identity: `x` and `x` with `positive=True` are different symbols. The
/// assumptions as given (SymPy's `_assumptions_orig`, used by `srepr`), in
/// the order given, are part of the node's identity but not of equality or
/// the hash, as in SymPy: symbols that differ only in them are distinct but
/// equal nodes.
///
/// A dummy (SymPy's `Dummy`) also has an index that makes it distinct from
/// every other symbol with the same name. A `Wild` carries its `exclude`
/// expressions and `properties` predicates, which are part of its identity
/// as in SymPy's `Wild._hashable_content`. A `WildFunction` (an atom in
/// SymPy too, matching any applied function) is a symbol node as well.
#[derive(Clone, Debug)]
pub struct Symbol {
    pub(super) name: Box<str>,
    pub(super) assumptions: Arc<[(crate::assume::Fact, bool)]>,
    pub(super) given: Box<[(crate::assume::Fact, bool)]>,
    pub(super) kind: SymbolKind,
    pub(super) identity_by_key: bool,
    /// Display-only metadata. For a native scalar this is the user's
    /// spelling when it differs from the name-table key. Otherwise it is
    /// `repr(name)` for a string subclass (a lark `Token` from `parse_latex`).
    pub(super) name_repr: Option<Box<str>>,
}

/// The tag of the key of a symbol made by `Symbol.__xnew__`
/// ([`Context::symbol_subclass_xnew`]): `(tag, unique, content)`.
const XNEW: &str = "Symbol.__xnew__ content";

/// What kind of SymPy symbol a [`Symbol`] node is.
#[derive(Clone, Debug)]
pub(super) enum SymbolKind {
    Plain,
    /// A native variable declared over an exact set. The set is part of
    /// identity but is not an operand of the symbol.
    Domain(Expr),
    Scripted(Expr, Arc<ScriptedName>),
    /// The domain and quantity kind are private children for context import.
    Quantity(Box<[Expr; 2]>, Option<Arc<ScriptedName>>),
    Dummy(Integer),
    Wild(Arc<WildSpec>),
    /// `WildFunction(name, nargs=...)`; `None` for any number of arguments.
    WildFunction(Option<Box<[usize]>>),
    /// A plain symbol of a user-defined subclass of `Symbol`: unequal to
    /// the `Symbol` with the same name, as in SymPy. The class's printer
    /// hooks apply to it. The key, if any, is more of its identity (what
    /// the class's `_hashable_content` adds, as the coordinate system of a
    /// `diffgeom.CoordinateSymbol`).
    Subclass(crate::opaque::OpaqueClass, Option<Expr>),
    /// A `Symbol` or `Dummy` with assumptions outside SymPy's fact
    /// vocabulary (`Symbol('i', below_fermi=True)`): SymPy keeps them in
    /// its assumptions, so they are part of its identity, with no
    /// deductions.
    Custom(Arc<CustomFacts>),
}

/// The assumptions of a [`SymbolKind::Custom`] symbol beyond SymPy's facts,
/// as given and sorted by name, and its dummy index if it is a `Dummy`.
#[derive(Debug, PartialEq)]
pub(super) struct CustomFacts {
    dummy: Option<Integer>,
    given: Box<[(Box<str>, bool)]>,
    sorted: Box<[(Box<str>, bool)]>,
}

impl PartialEq for SymbolKind {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (SymbolKind::Plain, SymbolKind::Plain) => true,
            (SymbolKind::Domain(a), SymbolKind::Domain(b))
            | (SymbolKind::Scripted(a, _), SymbolKind::Scripted(b, _)) => a == b,
            (SymbolKind::Quantity(a, _), SymbolKind::Quantity(b, _)) => a == b,
            (SymbolKind::Dummy(a), SymbolKind::Dummy(b)) => a == b,
            (SymbolKind::Wild(a), SymbolKind::Wild(b)) => a == b,
            (SymbolKind::WildFunction(a), SymbolKind::WildFunction(b)) => a == b,
            (SymbolKind::Subclass(a, ka), SymbolKind::Subclass(b, kb)) => a == b && ka == kb,
            (SymbolKind::Custom(a), SymbolKind::Custom(b)) => {
                a.dummy == b.dummy && a.sorted == b.sorted
            }
            _ => false,
        }
    }
}

impl SymbolKind {
    fn rank(&self) -> u8 {
        match self {
            SymbolKind::Plain => 0,
            SymbolKind::Dummy(_) => 1,
            SymbolKind::Wild(_) => 2,
            SymbolKind::WildFunction(_) => 3,
            SymbolKind::Subclass(..) => 4,
            SymbolKind::Custom(_) => 5,
            SymbolKind::Domain(_) => 6,
            SymbolKind::Scripted(..) => 7,
            SymbolKind::Quantity(..) => 8,
        }
    }

    pub(super) fn hash(&self, h: u64) -> u64 {
        match self {
            SymbolKind::Plain => h,
            SymbolKind::Domain(set) => mix(mix(h, 0xd7), set.0.hash),
            SymbolKind::Scripted(set, _) => mix(mix(h, 0xd8), set.0.hash),
            SymbolKind::Quantity(pair, _) => mix(mix(mix(h, 0xd9), pair[0].0.hash), pair[1].0.hash),
            SymbolKind::Dummy(i) => mix(mix(h, 0xd0), dummy_index_hash(i)),
            SymbolKind::Wild(w) => {
                let h = w.exclude.iter().fold(mix(h, 0xd1), |h, e| mix(h, e.0.hash));
                w.properties.iter().fold(h, |h, p| mix(h, p.id()))
            }
            SymbolKind::WildFunction(n) => n
                .iter()
                .flatten()
                .fold(mix(h, 0xd2 + n.is_some() as u64), |h, k| mix(h, *k as u64)),
            // By name, so that hashes are reproducible.
            SymbolKind::Subclass(c, k) => {
                let h = mix(h, hash_bytes(0xd4, c.name().as_bytes()));
                k.as_ref().map_or(h, |k| mix(mix(h, 0xd5), k.0.hash))
            }
            SymbolKind::Custom(c) => {
                let h = mix(mix(h, 0xd6), c.dummy.as_ref().map_or(0, dummy_index_hash));
                c.sorted
                    .iter()
                    .fold(h, |h, (k, v)| mix(hash_bytes(h, k.as_bytes()), *v as u64))
            }
        }
    }

    pub(super) fn cmp(&self, o: &Self) -> Ordering {
        self.rank().cmp(&o.rank()).then_with(|| match (self, o) {
            (SymbolKind::Domain(a), SymbolKind::Domain(b))
            | (SymbolKind::Scripted(a, _), SymbolKind::Scripted(b, _)) => a.cmp(b),
            (SymbolKind::Quantity(a, _), SymbolKind::Quantity(b, _)) => a.cmp(b),
            (SymbolKind::Dummy(a), SymbolKind::Dummy(b)) => a.cmp(b),
            (SymbolKind::Wild(a), SymbolKind::Wild(b)) => {
                a.exclude.cmp(&b.exclude).then_with(|| {
                    let ids =
                        |w: &WildSpec| w.properties.iter().map(|p| p.id()).collect::<Vec<_>>();
                    ids(a).cmp(&ids(b))
                })
            }
            (SymbolKind::WildFunction(a), SymbolKind::WildFunction(b)) => a.cmp(b),
            (SymbolKind::Subclass(a, ka), SymbolKind::Subclass(b, kb)) => a
                .name()
                .cmp(b.name())
                .then_with(|| a.id().cmp(&b.id()))
                .then_with(|| ka.cmp(kb)),
            (SymbolKind::Custom(a), SymbolKind::Custom(b)) => {
                a.sorted.cmp(&b.sorted).then_with(|| a.dummy.cmp(&b.dummy))
            }
            _ => Ordering::Equal,
        })
    }
}

/// A predicate of `Wild(..., properties=[...])`: SymPy calls each one on a
/// candidate expression, which matches only if all return true.
pub trait WildProperty: Send + Sync + std::fmt::Debug {
    /// The identity of the predicate (two Wilds are equal only if they have
    /// the same predicates).
    fn id(&self) -> u64;
    /// `f(expr)`, as a truth value.
    fn test(&self, e: &Expr) -> bool;
    /// For bindings that need their own object back.
    fn as_any(&self) -> &dyn std::any::Any;
}

/// The `exclude` and `properties` of a `Wild`.
#[derive(Debug)]
pub struct WildSpec {
    pub exclude: Box<[Expr]>,
    pub properties: Box<[Arc<dyn WildProperty>]>,
}

impl PartialEq for WildSpec {
    fn eq(&self, o: &Self) -> bool {
        self.exclude == o.exclude
            && self.properties.len() == o.properties.len()
            && self
                .properties
                .iter()
                .zip(o.properties.iter())
                .all(|(a, b)| a.id() == b.id())
    }
}

impl PartialEq for Symbol {
    fn eq(&self, o: &Self) -> bool {
        if self.identity_by_key || o.identity_by_key {
            return self.identity_by_key
                && o.identity_by_key
                && self.subclass_key() == o.subclass_key();
        }
        self.name == o.name && self.assumptions == o.assumptions && self.kind == o.kind
    }
}

impl Eq for Symbol {}

impl Symbol {
    pub fn name(&self) -> &str {
        match self.name_repr.as_deref() {
            Some(spelling) if self.declared_domain().is_some() => spelling,
            _ => &self.name,
        }
    }

    /// `repr(name)` when the name was a `str` subclass (see the field).
    pub fn name_repr(&self) -> Option<&str> {
        if self.declared_domain().is_some() {
            return None;
        }
        self.name_repr.as_deref()
    }

    /// The exact set a native declaration ranges over, if any.
    pub fn declared_domain(&self) -> Option<&Expr> {
        match &self.kind {
            SymbolKind::Domain(set) | SymbolKind::Scripted(set, _) => Some(set),
            SymbolKind::Quantity(pair, _) => Some(&pair[0]),
            _ => None,
        }
    }

    /// Script slots of a native symbol whose identity is not a short name.
    pub fn scripted_name(&self) -> Option<&ScriptedName> {
        match &self.kind {
            SymbolKind::Scripted(_, name) | SymbolKind::Quantity(_, Some(name)) => Some(name),
            _ => None,
        }
    }

    /// The kind declared with `quantity=`, if present.
    pub fn quantity_kind(&self) -> Option<&Expr> {
        match &self.kind {
            SymbolKind::Quantity(pair, _) => Some(&pair[1]),
            _ => None,
        }
    }

    /// Every expression that this symbol holds, for dropping them one by one.
    pub(super) fn into_children(self) -> Vec<Expr> {
        match self.kind {
            SymbolKind::Domain(e) | SymbolKind::Scripted(e, _) => vec![e],
            SymbolKind::Quantity(pair, _) => (*pair).into(),
            SymbolKind::Subclass(_, key) => key.into_iter().collect(),
            SymbolKind::Wild(spec) => {
                Arc::into_inner(spec).map_or_else(Vec::new, |spec| spec.exclude.into_vec())
            }
            SymbolKind::Plain
            | SymbolKind::Dummy(_)
            | SymbolKind::WildFunction(_)
            | SymbolKind::Custom(_) => Vec::new(),
        }
    }

    pub(super) fn declaration_args(&self) -> &[Expr] {
        match &self.kind {
            SymbolKind::Quantity(pair, _) => pair.as_slice(),
            _ => self.declared_domain().map_or(&[], std::slice::from_ref),
        }
    }

    pub(super) fn with_imported_declaration(&self, args: Vec<Expr>) -> Symbol {
        let mut copy = self.clone();
        let mut args = args.into_iter();
        let domain = args.next().expect("domain");
        copy.kind = match &self.kind {
            SymbolKind::Scripted(_, name) => SymbolKind::Scripted(domain, name.clone()),
            SymbolKind::Quantity(_, scripts) => SymbolKind::Quantity(
                Box::new([domain, args.next().expect("quantity kind")]),
                scripts.clone(),
            ),
            _ => SymbolKind::Domain(domain),
        };
        copy
    }

    /// The deduced assumptions, sorted by fact (SymPy's `_assumptions0`).
    pub fn assumptions(&self) -> &[(crate::assume::Fact, bool)] {
        &self.assumptions
    }

    /// The assumptions as given, in the order given.
    pub fn given(&self) -> &[(crate::assume::Fact, bool)] {
        &self.given
    }

    /// The index of a dummy symbol (SymPy's `dummy_index`), or `None` for
    /// an ordinary symbol.
    pub fn dummy_index(&self) -> Option<Integer> {
        match &self.kind {
            SymbolKind::Dummy(i) => Some(i.clone()),
            SymbolKind::Custom(c) => c.dummy.clone(),
            _ => None,
        }
    }

    /// The assumptions beyond SymPy's facts, in the order given (part of
    /// `_assumptions_orig` and `assumptions0`).
    pub fn custom_assumptions(&self) -> &[(Box<str>, bool)] {
        match &self.kind {
            SymbolKind::Custom(c) => &c.given,
            _ => &[],
        }
    }

    /// The `exclude` and `properties` of a `Wild`, or `None` for another
    /// kind of symbol.
    pub fn wild(&self) -> Option<&WildSpec> {
        match &self.kind {
            SymbolKind::Wild(w) => Some(w),
            _ => None,
        }
    }

    /// The class of a symbol of a user-defined subclass of `Symbol`, or
    /// `None` for a `Symbol` and bela's own kinds.
    pub fn subclass(&self) -> Option<&crate::opaque::OpaqueClass> {
        match &self.kind {
            SymbolKind::Subclass(c, _) => Some(c),
            _ => None,
        }
    }

    /// The key of a symbol of a user-defined subclass of `Symbol` made
    /// with one ([`Context::symbol_subclass_keyed`]).
    pub fn subclass_key(&self) -> Option<&Expr> {
        match &self.kind {
            SymbolKind::Subclass(_, k) => k.as_ref(),
            _ => None,
        }
    }

    /// The `_hashable_content` of a symbol made by
    /// [`Context::symbol_subclass_xnew`], as the tuple of its name, given
    /// assumptions and what the class adds.
    pub fn subclass_content(&self) -> Option<&Expr> {
        let k = self.subclass_key()?;
        match (k.node(), k.args()) {
            (Node::Compound(crate::Compound::Tuple, _), [tag, _, content]) if matches!(tag.node(), Node::Str(t) if &**t == XNEW) => {
                Some(content)
            }
            _ => None,
        }
    }

    /// Whether this is a `Wild`.
    pub fn is_wild(&self) -> bool {
        matches!(self.kind, SymbolKind::Wild(_))
    }

    /// Whether this is a `WildFunction`.
    pub fn is_wild_function(&self) -> bool {
        matches!(self.kind, SymbolKind::WildFunction(_))
    }

    /// The argument counts a `WildFunction` matches (`None` for any, and
    /// for other symbols).
    pub fn wild_function_nargs(&self) -> Option<&[usize]> {
        match &self.kind {
            SymbolKind::WildFunction(n) => n.as_deref(),
            _ => None,
        }
    }
}

impl Expr {
    /// Typed spelling of a native scalar or spatial declaration.
    pub fn native_symbol_name(&self) -> Option<&str> {
        match self.node() {
            Node::Symbol(s) if s.declared_domain().is_some() => Some(s.name()),
            Node::Compound(Compound::Ext(h), args) if h.has(crate::ext::flags::NATIVE_SYMBOL) => {
                match args[3].node() {
                    Node::Str(name) => Some(name),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

impl Context {
    pub(crate) fn new_symbol(&self, name: &str) -> Expr {
        let assumptions = crate::assume::closure_shared(&[]).expect("consistent");
        self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: Box::new([]),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::Plain,
        }))
    }

    /// `Symbol(name, **assumptions)` with a name of a `str` subclass whose
    /// `repr` is `name_repr` (a lark `Token`): equal to the symbol named by
    /// the plain string, but `srepr` shows the name's repr.
    pub fn symbol_with_name_repr(
        &self,
        name: &str,
        given: &[(crate::assume::Fact, bool)],
        name_repr: &str,
    ) -> crate::Result<Expr> {
        let assumptions = crate::assume::closure_shared(given)?;
        Ok(self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: given.into(),
            identity_by_key: false,
            name_repr: Some(name_repr.into()),
            kind: SymbolKind::Plain,
        })))
    }

    /// A symbol with assumptions, as SymPy's `Symbol(name, **assumptions)`.
    pub fn symbol_with(
        &self,
        name: &str,
        given: &[(crate::assume::Fact, bool)],
    ) -> crate::Result<Expr> {
        let assumptions = crate::assume::closure_shared(given)?;
        Ok(self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: given.into(),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::Plain,
        })))
    }

    /// Store the result of the native domain checker. `given` contains only
    /// ordinary scalar facts proved by the checker from `domain`.
    /// Callers must establish that the domain is a nonempty scalar set.
    pub fn symbol_with_declared_domain(
        &self,
        name: &str,
        domain: &Expr,
        given: &[(crate::assume::Fact, bool)],
    ) -> crate::Result<Expr> {
        self.symbol_with_quantity(name, domain, given, None)
    }

    pub fn symbol_with_quantity(
        &self,
        name: &str,
        domain: &Expr,
        given: &[(crate::assume::Fact, bool)],
        quantity: Option<&Expr>,
    ) -> crate::Result<Expr> {
        let kind = self.checked_symbol_kind(domain, quantity, None)?;
        let assumptions = crate::assume::closure_shared(given)?;
        let key = crate::native_names::canonical_name(name);
        let symbol = self.intern(Node::Symbol(Symbol {
            name: key.into(),
            assumptions,
            given: given.into(),
            kind,
            identity_by_key: false,
            name_repr: (name != key).then(|| name.into()),
        }));
        self.register_native_symbol(name, symbol)
    }

    /// Store a checked scalar declaration under its complete scripted identity.
    pub fn symbol_with_scripted_domain(
        &self,
        name: ScriptedName,
        domain: &Expr,
        given: &[(crate::assume::Fact, bool)],
    ) -> crate::Result<Expr> {
        self.symbol_with_scripted_quantity(name, domain, given, None)
    }

    pub fn symbol_with_scripted_quantity(
        &self,
        name: ScriptedName,
        domain: &Expr,
        given: &[(crate::assume::Fact, bool)],
        quantity: Option<&Expr>,
    ) -> crate::Result<Expr> {
        let key = name.source(None);
        let kind = self.checked_symbol_kind(domain, quantity, Some(Arc::new(name)))?;
        let assumptions = crate::assume::closure_shared(given)?;
        let symbol = self.intern(Node::Symbol(Symbol {
            name: key.clone().into(),
            assumptions,
            given: given.into(),
            kind,
            identity_by_key: false,
            name_repr: None,
        }));
        self.register_scripted_symbol(&key, symbol)
    }

    fn checked_symbol_kind(
        &self,
        domain: &Expr,
        quantity: Option<&Expr>,
        scripts: Option<Arc<ScriptedName>>,
    ) -> crate::Result<SymbolKind> {
        self.check(domain)?;
        Ok(if let Some(quantity) = quantity {
            self.check(quantity)?;
            if crate::dimension::units::kind(quantity).is_none() {
                return Err(crate::Error::Type(
                    "quantity must be a native quantity kind".into(),
                ));
            }
            SymbolKind::Quantity(Box::new([domain.clone(), quantity.clone()]), scripts)
        } else if let Some(scripts) = scripts {
            SymbolKind::Scripted(domain.clone(), scripts)
        } else {
            SymbolKind::Domain(domain.clone())
        })
    }

    pub(super) fn with_native_symbol_spelling(&self, e: &Expr, name: &str) -> Expr {
        if let Node::Symbol(s) = e.node()
            && matches!(
                s.kind,
                SymbolKind::Domain(_) | SymbolKind::Quantity(_, None)
            )
            && s.name() != name
        {
            let mut variant = s.clone();
            variant.name_repr = (name != s.name.as_ref()).then(|| name.into());
            return self.intern(Node::Symbol(variant));
        }
        if let Node::Compound(Compound::Ext(h), args) = e.node()
            && h.has(crate::ext::flags::NATIVE_SYMBOL)
            && !matches!(args[3].node(), Node::Str(spelling) if spelling.as_ref() == name)
        {
            let mut variant = args.clone();
            variant[3] = self.str_atom(name);
            return self.intern(Node::Compound(Compound::Ext(*h), variant));
        }
        e.clone()
    }

    /// `Symbol(name, integer=True)` (the diophantine solvers' parameters,
    /// also used by `ImageSet` intersection).
    pub fn int_symbol(&self, name: &str) -> crate::Result<Expr> {
        self.symbol_with(name, &[(crate::assume::Fact::Integer, true)])
    }

    /// A symbol of the user-defined subclass `class` of `Symbol`, as
    /// SymPy's `class(name, **assumptions)` for a subclass that keeps
    /// `Symbol.__new__`.
    pub fn symbol_subclass(
        &self,
        name: &str,
        given: &[(crate::assume::Fact, bool)],
        class: &crate::opaque::OpaqueClass,
    ) -> crate::Result<Expr> {
        self.symbol_subclass_keyed(name, given, class, None)
    }

    /// [`Context::symbol_subclass`] with a key: symbols with the same name
    /// and assumptions but different keys are different.
    pub fn symbol_subclass_keyed(
        &self,
        name: &str,
        given: &[(crate::assume::Fact, bool)],
        class: &crate::opaque::OpaqueClass,
        key: Option<Expr>,
    ) -> crate::Result<Expr> {
        let assumptions = crate::assume::closure_shared(given)?;
        Ok(self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: given.into(),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::Subclass(class.clone(), key),
        })))
    }

    /// `Symbol.__xnew__(cls, name, **given)` for a user subclass whose
    /// instances keep attributes of their own: a node of its own (`unique`
    /// is its alone), equal to the symbols of `class` with the same
    /// `_hashable_content`: its name and given assumptions (SymPy's
    /// `Symbol._hashable_content`), followed by `extra`, what the class's
    /// own `_hashable_content` adds.
    pub fn symbol_subclass_xnew(
        &self,
        name: &str,
        given: &[(crate::assume::Fact, bool)],
        class: &crate::opaque::OpaqueClass,
        unique: Expr,
        extra: Option<Expr>,
    ) -> crate::Result<Expr> {
        let assumptions = crate::assume::closure_shared(given)?;
        let mut sorted = given.to_vec();
        sorted.sort_by_key(|(f, _)| f.name());
        let mut items = vec![self.str_atom(name)];
        for (f, v) in sorted {
            items.push(self.str_atom(f.name()));
            items.push(self.boolean(v));
        }
        items.extend(extra);
        let content = self.tuple_(items);
        let key = self.tuple_(vec![self.str_atom(XNEW), unique, content.clone()]);
        Ok(self.intern_symbol_by_content(
            Node::Symbol(Symbol {
                name: name.into(),
                assumptions,
                given: given.into(),
                identity_by_key: false,
                name_repr: None,
                kind: SymbolKind::Subclass(class.clone(), Some(key)),
            }),
            content,
        ))
    }

    /// A symbol whose mathematical identity is entirely `key`. The caller
    /// includes its identity domain in that key. Display name/class remain
    /// private representation metadata, as for physics.vector.CoordinateSym.
    pub fn symbol_subclass_identity(
        &self,
        name: &str,
        class: &crate::opaque::OpaqueClass,
        key: Expr,
    ) -> crate::Result<Expr> {
        let assumptions = crate::assume::closure_shared(&[])?;
        Ok(self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: Box::new([]),
            kind: SymbolKind::Subclass(class.clone(), Some(key)),
            identity_by_key: true,
            name_repr: None,
        })))
    }

    /// A `Symbol` (`index` `None`) or a `Dummy` (with the dummy index, or
    /// `Some(None)` for a fresh one) with assumptions beyond SymPy's facts,
    /// `custom`. Without any, the plain symbol or dummy.
    pub fn symbol_custom(
        &self,
        name: Option<&str>,
        given: &[(crate::assume::Fact, bool)],
        custom: &[(String, bool)],
        dummy: Option<Option<Integer>>,
    ) -> crate::Result<Expr> {
        if custom.is_empty() {
            return match dummy {
                None => self.symbol_with(name.unwrap_or_default(), given),
                Some(index) => self.dummy_indexed(name, given, index),
            };
        }
        let fresh = match dummy {
            Some(index) => {
                let d = self.dummy_indexed(name, given, index)?;
                let Node::Symbol(s) = d.node() else {
                    unreachable!()
                };
                Some((s.name.clone(), s.dummy_index()))
            }
            None => None,
        };
        let (name, index): (Box<str>, Option<Integer>) = match fresh {
            Some((n, i)) => (n, i),
            None => (name.unwrap_or_default().into(), None),
        };
        let mut given_custom: Vec<(Box<str>, bool)> = vec![];
        // Only many facts are worth a table.
        let mut places = (custom.len() > 8).then(std::collections::HashMap::new);
        for (k, v) in custom {
            let place = match &mut places {
                Some(places) => *places.entry(k.as_str()).or_insert(given_custom.len()),
                None => {
                    let found = given_custom.iter().position(|(g, _)| **g == **k);
                    found.unwrap_or(given_custom.len())
                }
            };
            match given_custom.get_mut(place) {
                Some(e) => e.1 = *v,
                None => given_custom.push((k.as_str().into(), *v)),
            }
        }
        let mut sorted = given_custom.clone();
        sorted.sort();
        let assumptions = crate::assume::closure_shared(given)?;
        Ok(self.intern(Node::Symbol(Symbol {
            name,
            assumptions,
            given: given.into(),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::Custom(Arc::new(CustomFacts {
                dummy: index,
                given: given_custom.into(),
                sorted: sorted.into(),
            })),
        })))
    }

    /// A string atom, SymPy's `Str(name)`.
    pub fn str_atom(&self, name: &str) -> Expr {
        self.intern(Node::Str(name.into()))
    }

    /// A dummy symbol, as SymPy's `Dummy(name, **assumptions)`: distinct
    /// from every other symbol. With `index`, the dummy with that
    /// `dummy_index` (as `srepr` prints it); otherwise a fresh one. Without
    /// a name, it is named `Dummy_<n>` as in SymPy.
    pub fn dummy(
        &self,
        name: Option<&str>,
        given: &[(crate::assume::Fact, bool)],
        index: Option<u64>,
    ) -> crate::Result<Expr> {
        self.dummy_indexed(name, given, index.map(|i| Integer::from_big(i.into())))
    }

    /// A fresh `Dummy(name, real=True)`.
    pub fn real_dummy(&self, name: &str) -> Expr {
        self.dummy(Some(name), &[(crate::assume::Fact::Real, true)], None)
            .expect("consistent assumptions")
    }

    /// A Dummy with an arbitrary signed Python integer index (e.g. hash(arg)).
    pub fn dummy_indexed(
        &self,
        name: Option<&str>,
        given: &[(crate::assume::Fact, bool)],
        index: Option<Integer>,
    ) -> crate::Result<Expr> {
        let assumptions = crate::assume::closure_shared(given)?;
        let (name, index) = match (name, index) {
            (Some(n), Some(i)) => (n.to_string(), i),
            (name, _) => {
                let count = DUMMY_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                DUMMY_COUNTER.with_borrow(|counter| {
                    if let Some(counter) = counter {
                        counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    }
                });
                let name = name.map_or_else(|| format!("Dummy_{count}"), str::to_string);
                (name, Integer::from_big(auto_dummy_index(count).into()))
            }
        };
        Ok(self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: given.into(),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::Dummy(index),
        })))
    }

    /// A wild symbol, as SymPy's `Wild(name, exclude, properties,
    /// **assumptions)`.
    pub fn wild(
        &self,
        name: &str,
        given: &[(crate::assume::Fact, bool)],
        exclude: Vec<Expr>,
        properties: Vec<Arc<dyn WildProperty>>,
    ) -> crate::Result<Expr> {
        if !exclude.iter().all(|e| self.owns(e)) {
            return Err(crate::Error::ContextMismatch);
        }
        let assumptions = crate::assume::closure_shared(given)?;
        Ok(self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: given.into(),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::Wild(Arc::new(WildSpec {
                exclude: exclude.into(),
                properties: properties.into(),
            })),
        })))
    }

    /// SymPy's `WildFunction(name, nargs=nargs)`: matches any applied
    /// function (with one of the argument counts `nargs`, if given).
    pub fn wild_function(&self, name: &str, nargs: Option<Vec<usize>>) -> Expr {
        let assumptions = crate::assume::closure_shared(&[]).expect("consistent");
        let nargs = nargs.map(|mut n| {
            n.sort_unstable();
            n.dedup();
            n.into_boxed_slice()
        });
        self.intern(Node::Symbol(Symbol {
            name: name.into(),
            assumptions,
            given: Box::new([]),
            identity_by_key: false,
            name_repr: None,
            kind: SymbolKind::WildFunction(nargs),
        }))
    }
}

/// Dummies created so far (SymPy's `Dummy._count`).
static DUMMY_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many Dummies were numbered automatically (SymPy's `Dummy._count`).
pub fn dummy_count() -> u64 {
    DUMMY_COUNT.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    /// Where this thread counts the Dummies it numbers: the
    /// [`crate::par::DummiesMade`] of the region it runs in, if any.
    static DUMMY_COUNTER: std::cell::RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicU64>>> =
        const { std::cell::RefCell::new(None) };
}

/// Count the Dummies this thread numbers in `counter` (None: nowhere) from
/// now on, returning where it counted them before.
pub(crate) fn replace_dummy_counter(
    counter: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
) -> Option<std::sync::Arc<std::sync::atomic::AtomicU64>> {
    DUMMY_COUNTER.replace(counter)
}

/// Where this thread counts the Dummies it numbers.
pub(crate) fn dummy_counter() -> Option<std::sync::Arc<std::sync::atomic::AtomicU64>> {
    DUMMY_COUNTER.with_borrow(Clone::clone)
}

/// Give back the Dummy numbers `from..to` that a parallel region's workers
/// took, so that its serial rerun numbers its Dummies as the serial loop
/// would: only when the count is still `to`, that is when no other thread
/// took a number meanwhile (it would be issued twice). Returns whether the
/// numbers were given back.
pub fn rewind_dummy_count(from: u64, to: u64) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    DUMMY_COUNT
        .compare_exchange(to, from, Relaxed, Relaxed)
        .is_ok()
}

/// Account for private Dummies made by an accepted speculative call, without
/// constructing their nodes again.
pub(crate) fn skip_dummy_numbers(n: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    DUMMY_COUNT.fetch_add(n, Relaxed);
    DUMMY_COUNTER.with_borrow(|counter| {
        if let Some(counter) = counter {
            counter.fetch_add(n, Relaxed);
        }
    });
}

/// SymPy's `Dummy._count = n`: the next automatically numbered Dummy is
/// `Dummy_{n}`, with `dummy_index` the starting point (`dummy_numbers`) plus `n`.
pub fn set_dummy_count(n: u64) {
    DUMMY_COUNT.store(n, std::sync::atomic::Ordering::Relaxed);
}
