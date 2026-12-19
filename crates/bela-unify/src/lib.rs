//! `sympy.unify`: unification of expression trees (Russell and Norvig,
//! *Artificial Intelligence: A Modern Approach*, section 9.2), extended to
//! associative and commutative operators and explored lazily.
//!
//! The terms are the host's (Python objects in the bindings); a [`Host`]
//! says what each term is and how to compare and build them.
//!
//! - [`engine`]: the search, [`Unifier`].
//! - [`kbins`]: the groupings tried for associative and commutative args.

pub mod engine;
pub mod kbins;

pub use engine::{Host, Node, Subst, Unifier, occurs};

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;

    #[derive(Clone, Debug, PartialEq)]
    enum T {
        Var(&'static str),
        Atom(i64),
        Op(&'static str),
        C(Box<T>, Box<T>),
        Tup(Vec<T>),
    }

    fn c(op: &'static str, args: Vec<T>) -> T {
        T::C(Box::new(T::Op(op)), Box::new(T::Tup(args)))
    }

    struct Toy;

    impl Host for Toy {
        type Term = T;
        type Error = Infallible;

        fn node(&self, t: &T) -> Result<Node<T>, Infallible> {
            Ok(match t {
                T::Var(_) => Node::Var,
                T::C(op, args) => Node::Compound {
                    op: (**op).clone(),
                    args: (**args).clone(),
                },
                T::Tup(items) => Node::Seq(items.clone()),
                _ => Node::Leaf,
            })
        }

        fn eq(&self, a: &T, b: &T) -> Result<bool, Infallible> {
            Ok(a == b)
        }

        fn valid(&self, _: &T, _: &T) -> Result<bool, Infallible> {
            Ok(true)
        }

        fn is_associative(&self, t: &T) -> Result<bool, Infallible> {
            Ok(matches!(t, T::C(op, _) if matches!(**op, T::Op("Add" | "CAdd"))))
        }

        fn is_commutative(&self, t: &T) -> Result<bool, Infallible> {
            Ok(matches!(t, T::C(op, _) if **op == T::Op("CAdd")))
        }

        fn compound(&self, op: &T, args: Vec<T>, _: Option<&T>) -> Result<T, Infallible> {
            Ok(T::C(Box::new(op.clone()), Box::new(T::Tup(args))))
        }
    }

    fn all(x: T, y: T) -> Vec<Subst<T>> {
        let mut u = Unifier::new(x, y, Vec::new());
        let mut out = Vec::new();
        while let Some(s) = u.next(&Toy).unwrap() {
            out.push(s);
        }
        out
    }

    #[test]
    fn basic() {
        let (x, y) = (T::Var("x"), T::Var("y"));
        assert_eq!(
            all(T::Atom(1), x.clone()),
            vec![vec![(x.clone(), T::Atom(1))]]
        );
        assert_eq!(all(T::Atom(1), T::Atom(1)), vec![vec![]]);
        let pair = T::Tup(vec![T::Atom(1), T::Atom(2)]);
        assert!(all(pair.clone(), T::Tup(vec![x.clone(), x.clone()])).is_empty());
        assert_eq!(all(pair, T::Tup(vec![x.clone(), y.clone()])).len(), 1);
        // The occur check.
        assert!(all(x.clone(), T::Tup(vec![x])).is_empty());
    }

    #[test]
    fn commutative_counts() {
        let vars = c("CAdd", vec![T::Var("x"), T::Var("y")]);
        assert_eq!(
            all(c("CAdd", vec![T::Atom(1), T::Atom(2)]), vars.clone()).len(),
            2
        );
        assert_eq!(
            all(c("CAdd", vec![T::Atom(1), T::Atom(2), T::Atom(3)]), vars).len(),
            12
        );
    }
}
