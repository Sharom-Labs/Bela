//! Native polynomial owner model, relocated without data changes.

/// The payload of [`Value::Groebner`].
#[derive(Clone, Debug)]
pub struct GroebnerValue {
    pub g: bela_polytools::groebner::GroebnerBasis,
    /// SymPy's `polys` option: the items are `Poly`s, else expressions.
    pub polys: bool,
}
