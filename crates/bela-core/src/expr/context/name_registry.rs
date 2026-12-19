//! Admission for user-facing native names. The compatibility interner and
//! unnamed engine temporaries do not use this table.
use super::{Context, NodeInner};
use crate::function::{FunctionHead, HeadInner};
use crate::native_names::{builtin, canonical_name, former_greek_function};
use crate::{Error, Expr, Node, Result};
use std::collections::HashMap;
use std::sync::Weak;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Symbol,
    Pattern,
}

#[derive(Clone)]
enum Binding {
    Expr(Kind, Weak<NodeInner>),
    Function(Weak<HeadInner>),
}

impl Binding {
    fn uses(&self) -> usize {
        match self {
            Self::Expr(_, value) => value.strong_count(),
            Self::Function(value) => value.strong_count(),
        }
    }
}

#[derive(Default)]
pub(crate) struct NativeNames {
    names: HashMap<Box<str>, Binding>,
    scripted: HashMap<Box<str>, Weak<NodeInner>>,
    scripted_sweep_at: usize,
    sweep_at: usize,
}

impl NativeNames {
    fn insert(&mut self, name: &str, binding: Binding) {
        if self.names.len() >= self.sweep_at {
            self.names.retain(|_, value| value.uses() > 0);
            self.sweep_at = self.names.len().saturating_mul(2).max(32);
        }
        self.names.insert(name.into(), binding);
    }
}

fn describe(kind: Kind, e: &Expr) -> String {
    match kind {
        Kind::Pattern => format!("pattern variable {e:?}"),
        Kind::Symbol => match e.node() {
            Node::Symbol(s) => s.declared_domain().map_or_else(
                || format!("symbol {e:?}"),
                |domain| {
                    let quantity = s.quantity_kind().and_then(crate::dimension::units::kind);
                    match quantity {
                        Some((name, _)) => {
                            format!("symbol with domain {domain} and quantity {name}")
                        }
                        None => format!("symbol with domain {domain}"),
                    }
                },
            ),
            _ => {
                // The display form of a spatial symbol is only its name.
                // Include its constructor parameters to distinguish spaces.
                let parameters = e
                    .args()
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "spatial symbol {}({parameters})",
                    crate::order::class_name(e)
                )
            }
        },
    }
}

fn conflict(name: &str, old: &str, new: &str, uses: usize, suggest_pattern: bool) -> Error {
    let mut msg = format!(
        "{name:?} is already a {old} ({uses} live value reference(s)); cannot declare a {new}"
    );
    if suggest_pattern {
        msg.push_str(&format!("; try a trailing underscore, such as {name}_"));
    }
    Error::NameConflict(msg)
}

fn reserved(name: &str, old: &str, new: &str, pattern: bool) -> Error {
    let mut msg = format!("{name:?} is a {old}; cannot declare a {new}");
    if pattern {
        msg.push_str(&format!("; try a trailing underscore, such as {name}_"));
    }
    Error::NameConflict(msg)
}

// Cached engine results, or host reference cycles not yet collected, may
// still own nodes nobody is using. Retry only the contended-name path,
// outside the table lock; normal creation does not clear caches or run a
// garbage collection.
fn retry<T>(mut f: impl FnMut() -> Result<T>) -> Result<T> {
    match f() {
        Err(Error::NameConflict(_)) => {
            crate::release_unreachable_names();
            crate::build::clear_thread_memos();
            crate::clear_caches();
            f()
        }
        result => result,
    }
}

impl Context {
    /// The fast path for repeating a scalar symbol's exact declared domain.
    pub fn lookup_native_symbol_domain(&self, name: &str, domain: &Expr) -> Option<Expr> {
        if !self.owns(domain) {
            return None;
        }
        let names = self
            .0
            .native_names
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Binding::Expr(Kind::Symbol, value) = names.names.get(canonical_name(name))? else {
            return None;
        };
        let value = Expr(value.upgrade()?);
        drop(names);
        match value.node() {
            Node::Symbol(s)
                if s.quantity_kind().is_none() && s.declared_domain() == Some(domain) =>
            {
                Some(self.with_native_symbol_spelling(&value, name))
            }
            Node::Compound(crate::Compound::Ext(h), args)
                if h.has(crate::ext::flags::NATIVE_SYMBOL) && &args[2] == domain =>
            {
                Some(self.with_native_symbol_spelling(&value, name))
            }
            _ => None,
        }
    }

    /// Look up a live user symbol for native mathematical text. A name of
    /// another kind cannot silently create a new scalar.
    pub fn lookup_native_symbol(&self, name: &str) -> Result<Option<Expr>> {
        if let Some(old) = builtin(canonical_name(name)) {
            return Err(reserved(name, old, "symbol", false));
        }
        retry(|| {
            let names = self
                .0
                .native_names
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match names.names.get(canonical_name(name)) {
                Some(Binding::Expr(Kind::Symbol, value)) => {
                    let value = value.upgrade().map(Expr);
                    drop(names);
                    Ok(value.map(|v| self.with_native_symbol_spelling(&v, name)))
                }
                Some(value) if value.uses() > 0 => Err(conflict(
                    name,
                    match value {
                        Binding::Function(_) => "user function",
                        Binding::Expr(..) => "pattern variable",
                    },
                    "symbol",
                    value.uses(),
                    false,
                )),
                _ => Ok(None),
            }
        })
    }

    /// Resolve a user call in native text. A symbol or pattern variable is
    /// never interpreted as a function just because it is followed by `(`.
    pub fn lookup_native_function(&self, name: &str) -> Result<Option<FunctionHead>> {
        let names = self
            .0
            .native_names
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        match names.names.get(canonical_name(name)) {
            Some(Binding::Function(value)) => Ok(value.upgrade().map(FunctionHead)),
            Some(Binding::Expr(kind, value)) if value.strong_count() > 0 => {
                let kind = match kind {
                    Kind::Symbol => "symbol",
                    Kind::Pattern => "pattern variable",
                };
                Err(Error::InvalidArgument(format!(
                    "{name} is a {kind}, not a function"
                )))
            }
            _ => Ok(None),
        }
    }

    /// Resolve a scripted identity, disjoint from arbitrary plain names.
    pub fn lookup_scripted_symbol(&self, key: &str) -> Option<Expr> {
        self.0
            .native_names
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .scripted
            .get(key)?
            .upgrade()
            .map(Expr)
    }

    pub(crate) fn register_scripted_symbol(&self, key: &str, e: Expr) -> Result<Expr> {
        retry(|| {
            let mut names = self
                .0
                .native_names
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(old) = names.scripted.get(key).and_then(Weak::upgrade).map(Expr) {
                if old == e {
                    return Ok(e.clone());
                }
                drop(names);
                return Err(conflict(
                    key,
                    &describe(Kind::Symbol, &old),
                    &describe(Kind::Symbol, &e),
                    std::sync::Arc::strong_count(&old.0) - 1,
                    false,
                ));
            }
            if names.scripted.len() >= names.scripted_sweep_at {
                names.scripted.retain(|_, value| value.strong_count() > 0);
                names.scripted_sweep_at = names.scripted.len().saturating_mul(2).max(32);
            }
            names
                .scripted
                .insert(key.into(), std::sync::Arc::downgrade(&e.0));
            Ok(e.clone())
        })
    }

    /// Admit a user symbol (scalar or spatial) under its name.
    pub fn register_native_symbol(&self, name: &str, e: Expr) -> Result<Expr> {
        self.register_named_expr(name, Kind::Symbol, e)
    }

    /// Admit a user pattern variable under its name.
    pub fn register_native_pattern(&self, name: &str, e: Expr) -> Result<Expr> {
        self.register_named_expr(name, Kind::Pattern, e)
    }

    fn register_named_expr(&self, name: &str, kind: Kind, e: Expr) -> Result<Expr> {
        self.check_owned(&e)?;
        if let Some(old) = builtin(canonical_name(name)) {
            return Err(reserved(
                name,
                old,
                if kind == Kind::Pattern {
                    "pattern variable"
                } else {
                    "symbol"
                },
                kind == Kind::Pattern,
            ));
        }
        retry(|| {
            let mut names = self
                .0
                .native_names
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let key = canonical_name(name);
            match names.names.get(key) {
                Some(Binding::Expr(old_kind, weak)) => {
                    let uses = weak.strong_count();
                    if let Some(old) = weak.upgrade().map(Expr) {
                        let old_kind = *old_kind;
                        if old_kind == kind && old == e {
                            return Ok(e.clone());
                        }
                        drop(names);
                        return Err(conflict(
                            name,
                            &describe(old_kind, &old),
                            &describe(kind, &e),
                            uses,
                            kind == Kind::Pattern,
                        ));
                    }
                }
                Some(value @ Binding::Function(_)) if value.uses() > 0 => {
                    let uses = value.uses();
                    drop(names);
                    return Err(conflict(
                        name,
                        "user function",
                        &describe(kind, &e),
                        uses,
                        kind == Kind::Pattern,
                    ));
                }
                _ => {}
            }
            // A display variant keeps its equality anchor alive. Track
            // that anchor, not a particular spelling, for the name's lifetime.
            let anchor = e.0.anchor.as_ref().unwrap_or(&e);
            names.insert(
                key,
                Binding::Expr(kind, std::sync::Arc::downgrade(&anchor.0)),
            );
            Ok(e.clone())
        })
    }

    /// Admit a user function, reusing the head for equivalent declarations.
    /// The supplied comparison must not invoke callbacks or mutate this table.
    pub fn register_native_function(
        &self,
        head: FunctionHead,
        same_definition: impl Fn(&FunctionHead, &FunctionHead) -> bool,
        describe_function: impl Fn(&FunctionHead) -> String,
    ) -> Result<FunctionHead> {
        let name = head.name();
        let key = canonical_name(name);
        if let Some(replacement) = former_greek_function(key) {
            return Err(Error::NameConflict(format!(
                "{name:?} is a built-in function's former name; use {replacement}"
            )));
        }
        if let Some(old) = builtin(key) {
            return Err(reserved(name, old, "user function", false));
        }
        retry(|| {
            let mut names = self
                .0
                .native_names
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match names.names.get(key) {
                Some(Binding::Function(weak)) => {
                    let uses = weak.strong_count();
                    if let Some(old) = weak.upgrade().map(FunctionHead) {
                        if same_definition(&old, &head) {
                            return Ok(old);
                        }
                        drop(names);
                        return Err(conflict(
                            name,
                            &describe_function(&old),
                            &describe_function(&head),
                            uses,
                            false,
                        ));
                    }
                }
                Some(Binding::Expr(kind, weak)) => {
                    let uses = weak.strong_count();
                    if let Some(old) = weak.upgrade().map(Expr) {
                        let kind = *kind;
                        drop(names);
                        return Err(conflict(
                            name,
                            &describe(kind, &old),
                            &describe_function(&head),
                            uses,
                            false,
                        ));
                    }
                }
                None => {}
            }
            names.insert(key, Binding::Function(std::sync::Arc::downgrade(&head.0)));
            Ok(head.clone())
        })
    }
}
