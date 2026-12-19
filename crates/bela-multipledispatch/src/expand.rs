//! Union types: a signature entry may list alternatives, and the signature
//! stands for each choice of one alternative per entry.

/// A signature entry: one type, or alternatives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry<T> {
    One(T),
    Union(Vec<T>),
}

/// Every signature `entries` stands for. The first entry varies fastest,
/// as in `sympy.multipledispatch.utils.expand_tuples`.
pub fn expand<T: Clone>(entries: &[Entry<T>]) -> Vec<Vec<T>> {
    let Some((head, tail)) = entries.split_first() else {
        return vec![vec![]];
    };
    let rest = expand(tail);
    let choices = match head {
        Entry::One(t) => std::slice::from_ref(t),
        Entry::Union(ts) => ts.as_slice(),
    };
    let mut out = Vec::with_capacity(rest.len() * choices.len());
    for r in &rest {
        for c in choices {
            let mut sig = Vec::with_capacity(r.len() + 1);
            sig.push(c.clone());
            sig.extend(r.iter().cloned());
            out.push(sig);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Entry::{One, Union};
    use super::*;

    #[test]
    fn expands_unions() {
        assert_eq!(
            expand(&[One(1), Union(vec![2, 3])]),
            vec![vec![1, 2], vec![1, 3]]
        );
        assert_eq!(expand(&[One(1), One(2)]), vec![vec![1, 2]]);
        assert_eq!(
            expand(&[Union(vec![1, 2]), Union(vec![3, 4])]),
            vec![vec![1, 3], vec![2, 3], vec![1, 4], vec![2, 4]]
        );
        assert_eq!(expand::<i32>(&[]), vec![Vec::<i32>::new()]);
    }
}
