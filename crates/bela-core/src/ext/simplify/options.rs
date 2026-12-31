//! Kernel wire data for simplification services.

/// `simplify`'s options (`measure` is always `count_ops`).
#[derive(Clone, Copy, Debug)]
pub struct SimplifyOpts {
    /// `None` for `ratio=oo`.
    pub ratio: Option<f64>,
    pub inverse: bool,
    pub doit: bool,
    /// `rational`: `Some(true)` rationalizes Floats first, `None` also
    /// turns the result back into Floats.
    pub rational: Option<bool>,
    /// Also try what only a call by the user does: factoring, rationalizing
    /// and denesting numbers, and recognizing zero.
    pub wider: bool,
}

impl Default for SimplifyOpts {
    fn default() -> Self {
        SimplifyOpts {
            ratio: Some(1.7),
            inverse: false,
            doit: true,
            rational: Some(false),
            wider: false,
        }
    }
}
