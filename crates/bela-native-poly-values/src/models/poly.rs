//! Native polynomial owner model, relocated without data changes.

/// The payload of [`Value::Poly`].
#[derive(Clone, Debug)]
pub struct PolyValue {
    pub poly: bela_polytools::poly::Poly,
    /// A `PurePoly` (equality ignores the generators).
    pub pure: bool,
}
