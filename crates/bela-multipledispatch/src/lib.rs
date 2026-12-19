//! `sympy.multipledispatch`: choosing an implementation by the types of
//! the arguments.
//!
//! The types are the host's (Python classes in the bindings); this module
//! only needs their subclass relation and MRO lengths, given by a
//! [`Lattice`].
//!
//! - [`conflict`]: specificity of signatures, their ambiguities and the
//!   order a dispatcher tries them in.
//! - [`toposort`]: the topological sort that order comes from.
//! - [`expand`]: union types, a signature entry standing for several types.

pub mod conflict;
pub mod dispatch;
pub mod expand;
pub mod toposort;

/// The subclass relation of the host's types.
pub trait Lattice {
    type Ty;
    type Error;

    /// Is `a` a subclass of `b` (`issubclass(a, b)`)?
    fn is_subclass(&self, a: &Self::Ty, b: &Self::Ty) -> Result<bool, Self::Error>;

    /// The length of `t`'s method resolution order.
    fn mro_len(&self, t: &Self::Ty) -> Result<usize, Self::Error>;
}

#[cfg(test)]
pub(crate) mod tests {
    use super::Lattice;
    use std::convert::Infallible;

    /// A toy class tree: each class's parent, `None` for the root.
    pub struct Tree(pub Vec<Option<usize>>);

    impl Tree {
        fn ancestors(&self, mut t: usize) -> Vec<usize> {
            let mut out = vec![t];
            while let Some(p) = self.0[t] {
                out.push(p);
                t = p;
            }
            out
        }
    }

    impl Lattice for Tree {
        type Ty = usize;
        type Error = Infallible;

        fn is_subclass(&self, a: &usize, b: &usize) -> Result<bool, Infallible> {
            Ok(self.ancestors(*a).contains(b))
        }

        fn mro_len(&self, t: &usize) -> Result<usize, Infallible> {
            Ok(self.ancestors(*t).len())
        }
    }
}
