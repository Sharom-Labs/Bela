//! SymPy's `RootSystem`: the simple roots, all the roots and the root
//! space of a Cartan type.

use super::cartan_type::CartanType;
use super::error::Result;
use super::scalar::Root;

/// `simple_roots()`: the simple roots 1..=rank, in order.
pub fn simple_roots(ct: &CartanType) -> Result<Vec<Root>> {
    let mut roots = Vec::new();
    for i in 1..=ct.rank() {
        // Every type has its simple roots 1..=rank.
        roots.push(ct.simple_root(i)?.expect("a simple root"));
    }
    Ok(roots)
}

/// `all_roots()`: the positive roots, then their negatives in the same
/// order (SymPy's dict keys continue from the last positive root).
pub fn all_roots(ct: &CartanType) -> Vec<Root> {
    let mut roots = ct.positive_roots();
    let negative: Vec<Root> = roots
        .iter()
        .map(|r| r.iter().map(|&x| -x).collect())
        .collect();
    roots.extend(negative);
    roots
}

/// `root_space()`: `"alpha[1] + ... + alpha[n]"`.
pub fn root_space(ct: &CartanType) -> String {
    (1..=ct.rank())
        .map(|i| format!("alpha[{i}]"))
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Scalar, Series};

    #[test]
    fn a3() {
        let ct = CartanType::new(Series::A, 3).unwrap();
        assert_eq!(root_space(&ct), "alpha[1] + alpha[2] + alpha[3]");
        let all = all_roots(&ct);
        assert_eq!(all.len(), 12);
        assert_eq!(all[6], [-1, 1, 0, 0].map(Scalar::Int));
        assert_eq!(
            simple_roots(&ct).unwrap()[2],
            [0, 0, 1, -1].map(Scalar::Int)
        );
    }
}
