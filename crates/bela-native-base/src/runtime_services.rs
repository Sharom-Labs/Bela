//! Neutral, immutable helpers supplied by the owners of expression codecs.
//! Services contain no runtime state or concrete subsystem types.
use crate::{Ctx, Result, Value};
use std::sync::OnceLock;
use bela_core::{Context, Expr, Hints};

/// The quantum owner supplies the ordered expansion of quantum hints.
pub type QuantumExpand = fn(&Context, &Expr, &Hints, bool, bool) -> bela_core::Result<Expr>;

pub const QUANTUM_EXPAND: &str = "runtime.quantum-expand/v1";

/// Exact constructor options for a configured pattern variable. A property
/// without a source spelling makes the whole constructor unavailable.
pub enum PatternSourceOption {
    MatchName(String),
    MatchFunction(bela_core::function::FunctionHead),
    MatchHead(Expr),
    Default(Expr),
}

pub type PatternSource = fn(&Ctx<'_>, &Expr) -> Option<Vec<PatternSourceOption>>;
pub const PATTERN_SOURCE: &str = "runtime.pattern-source/v1";

pub struct Parsing {
    pub string_value: fn(&Context, &str) -> Result<Value>,
    pub expression: fn(&Context, &str) -> Result<Expr>,
}
#[inline]
pub fn parsing() -> &'static Parsing {
    static SERVICE: OnceLock<&'static Parsing> = OnceLock::new();
    SERVICE.get_or_init(|| {
        crate::registry::service("runtime.parsing/v1").expect("parsing owner installed")
    })
}
pub struct DictionaryExpression {
    pub construct: fn(&Context, Vec<(Expr, Expr)>) -> Result<Expr>,
}
#[inline]
pub fn dictionary_expression() -> &'static DictionaryExpression {
    static SERVICE: OnceLock<&'static DictionaryExpression> = OnceLock::new();
    SERVICE.get_or_init(|| {
        crate::registry::service("runtime.dictionary-expression/v1")
            .expect("dictionary expression owner installed")
    })
}
pub struct ClassMetadata {
    pub mro: fn(&Expr) -> Vec<&'static str>,
    pub class_repr: fn(&str, bool) -> String,
    pub string_repr: fn(&str) -> String,
}
#[inline]
pub fn class_metadata() -> &'static ClassMetadata {
    static SERVICE: OnceLock<&'static ClassMetadata> = OnceLock::new();
    SERVICE.get_or_init(|| {
        crate::registry::service("runtime.class-metadata/v1")
            .expect("class metadata owner installed")
    })
}
pub struct ExpressionIteration {
    pub iterable: fn(&Expr) -> bool,
    pub iterator: fn(&Expr) -> Result<Option<Value>>,
}
#[inline]
pub fn expression_iteration() -> &'static ExpressionIteration {
    static SERVICE: OnceLock<&'static ExpressionIteration> = OnceLock::new();
    SERVICE.get_or_init(|| {
        crate::registry::service("runtime.expression-iteration/v1")
            .expect("expression iteration owner installed")
    })
}
/// Run a caller closure inside its original owner scope. The caller retains its
/// generic result on its stack; no Any boxing or lifetime erasure is needed.
pub struct QuantityScope {
    pub run: fn(&Ctx<'_>, &crate::call_hooks::Stash, &mut dyn FnMut()),
}
#[inline]
pub fn quantity_scope() -> &'static QuantityScope {
    static SERVICE: OnceLock<&'static QuantityScope> = OnceLock::new();
    SERVICE.get_or_init(|| {
        crate::registry::service("runtime.quantity-scope/v1")
            .expect("quantity scope owner installed")
    })
}

/// Context-free legacy text selection, separate from mathematical protocols.
/// A text-only owner must not shadow another owner's ValueProtocols.
pub enum TextSelector {
    Family(bela_core::ext::FamilyId),
    OpaqueShape(&'static str, usize),
}
pub struct ExpressionText {
    pub selector: TextSelector,
    pub render: fn(&Expr, crate::payload::Render) -> Result<Option<String>>,
}
#[inline]
pub fn special_expression_text(
    expression: &Expr,
    mode: crate::payload::Render,
) -> Result<Option<String>> {
    use std::collections::HashMap;
    struct Index {
        families: Vec<Vec<&'static ExpressionText>>,
        opaque: Vec<((&'static str, usize), Vec<&'static ExpressionText>)>,
    }
    static INDEX: OnceLock<Index> = OnceLock::new();
    // Ordinary scalars do not even initialize/search owner metadata.
    if !matches!(
        expression.node(),
        bela_core::Node::Opaque(..) | bela_core::Node::Compound(bela_core::Compound::Ext(_), _)
    ) {
        return Ok(None);
    }
    let index = INDEX.get_or_init(|| {
        let mut families: Vec<Vec<&'static ExpressionText>> = Vec::new();
        let mut opaque: HashMap<(&'static str, usize), Vec<&'static ExpressionText>> =
            HashMap::new();
        for service in crate::registry::services::<ExpressionText>() {
            match service.selector {
                TextSelector::Family(family) => {
                    let slot = family.0 as usize;
                    if families.len() <= slot {
                        families.resize_with(slot + 1, Vec::new);
                    }
                    families[slot].push(service);
                }
                TextSelector::OpaqueShape(name, arity) => {
                    opaque.entry((name, arity)).or_default().push(service);
                }
            }
        }
        let mut opaque: Vec<_> = opaque.into_iter().collect();
        opaque.sort_by_key(|(key, _)| *key);
        Index { families, opaque }
    });
    let selected = match expression.node() {
        bela_core::Node::Compound(bela_core::Compound::Ext(head), _) => {
            index.families.get(head.family.0 as usize)
        }
        bela_core::Node::Opaque(class, args) => index
            .opaque
            .binary_search_by_key(&(class.name(), args.len()), |(key, _)| *key)
            .ok()
            .map(|slot| &index.opaque[slot].1),
        _ => unreachable!(),
    };
    if let Some(selected) = selected {
        for service in selected {
            if let Some(text) = (service.render)(expression, mode)? {
                return Ok(Some(text));
            }
        }
    }
    Ok(None)
}

pub struct Picture {
    pub decode: fn(&dyn crate::Host, &Value) -> Result<crate::owned_transport::Owned>,
}
pub fn picture() -> &'static Picture {
    static OWNER: OnceLock<&'static Picture> = OnceLock::new();
    OWNER.get_or_init(|| {
        crate::registry::service("runtime.picture/v1").expect("picture owner installed")
    })
}
