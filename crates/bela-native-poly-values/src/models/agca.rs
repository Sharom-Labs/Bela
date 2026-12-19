//! Native polynomial owner model, relocated without data changes.
use crate::Value;
use std::sync::Arc;

/// The runtime class of an AGCA element, independent of its coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleElementKind {
    Free,
    Quotient,
}

/// Owned native data plus the source parent (including host metadata).
#[derive(Clone, Debug)]
pub struct ModuleElementValue {
    pub module: Arc<bela_polys::agca::Module>,
    pub source: Value,
    pub data: bela_polys::agca::Vector,
    pub kind: ModuleElementKind,
}

impl ModuleElementValue {
    pub fn class_name(&self) -> &'static str {
        match self.kind {
            ModuleElementKind::Free => "FreeModuleElement",
            ModuleElementKind::Quotient => "QuotientModuleElement",
        }
    }
}

/// The payload of [`Value::Elem`].
#[derive(Clone, Debug)]
/// Source ideal metadata is independent of the backing module's ring.
/// SymPy permits ModuleImplementedIdeal(R, module_over_S).
pub struct IdealValue {
    pub ring: bela_polys::domain::Dom,
    pub m: Arc<bela_polys::agca::Module>,
}
