//! Native polynomial owner model, relocated without data changes.

pub struct Element {
    pub rational_source: bela_polys::pythonrational::Metadata,
    /// Keep an engine parent graph alive even after its ring handle is released.
    pub parent: Option<crate::shared::SharedObject>,
    pub dom: bela_polys::domain::Dom,
    pub coef: bela_polys::domain::Coef,
}
