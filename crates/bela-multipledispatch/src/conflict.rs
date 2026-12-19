//! Specificity, ambiguity and resolution order of type signatures
//! (`sympy.multipledispatch.conflict`).
//!
//! A signature is a slice of types. Signatures are compared position by
//! position through the host's subclass relation.

use super::Lattice;
use super::toposort::{Cycle, toposort};

/// `a` is consistent with and at least as specific as `b`: same length
/// and each type of `a` a subclass of the one in `b`.
pub fn supercedes<L: Lattice>(l: &L, a: &[L::Ty], b: &[L::Ty]) -> Result<bool, L::Error> {
    supercedes_by(a, b, |x, y| l.is_subclass(x, y))
}

/// The same relation using a live subclass callback, without requiring an
/// unused MRO protocol from an identity-only or matching-only consumer.
pub fn supercedes_by<T, E>(
    a: &[T],
    b: &[T],
    mut subclass: impl FnMut(&T, &T) -> Result<bool, E>,
) -> Result<bool, E> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        if !subclass(x, y)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Some argument list can match both `a` and `b`: at each position one
/// type is a subclass of the other.
pub fn consistent<L: Lattice>(l: &L, a: &[L::Ty], b: &[L::Ty]) -> Result<bool, L::Error> {
    if a.len() != b.len() {
        return Ok(false);
    }
    for (x, y) in a.iter().zip(b) {
        if !(l.is_subclass(x, y)? || l.is_subclass(y, x)?) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `a` and `b` are consistent but neither is more specific.
pub fn ambiguous<L: Lattice>(l: &L, a: &[L::Ty], b: &[L::Ty]) -> Result<bool, L::Error> {
    Ok(consistent(l, a, b)? && !(supercedes(l, a, b)? || supercedes(l, b, a)?))
}

/// The pairs `(i, j)`, `i < j`, of ambiguous signatures that no third
/// signature more specific than both resolves.
pub fn ambiguities<L, S>(l: &L, sigs: &[S]) -> Result<Vec<(usize, usize)>, L::Error>
where
    L: Lattice,
    S: AsRef<[L::Ty]>,
{
    let mut out = Vec::new();
    for (i, a) in sigs.iter().enumerate() {
        for (j, b) in sigs.iter().enumerate().skip(i + 1) {
            let (a, b) = (a.as_ref(), b.as_ref());
            if !ambiguous(l, a, b)? {
                continue;
            }
            let mut resolved = false;
            for c in sigs {
                let c = c.as_ref();
                if supercedes(l, c, a)? && supercedes(l, c, b)? {
                    resolved = true;
                    break;
                }
            }
            if !resolved {
                out.push((i, j));
            }
        }
    }
    Ok(out)
}

/// A signature that would break the ambiguity of `sigs`: at each position
/// the type with the longest MRO, the first such on ties. Each entry is
/// the index of the signature the type comes from. `None` when `sigs` is
/// empty or its signatures differ in length.
pub fn super_signature<L, S>(l: &L, sigs: &[S]) -> Result<Option<Vec<usize>>, L::Error>
where
    L: Lattice,
    S: AsRef<[L::Ty]>,
{
    let Some(first) = sigs.first() else {
        return Ok(None);
    };
    let n = first.as_ref().len();
    if sigs.iter().any(|s| s.as_ref().len() != n) {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(n);
    for pos in 0..n {
        let mut best = (0, l.mro_len(&first.as_ref()[pos])?);
        for (k, s) in sigs.iter().enumerate().skip(1) {
            let len = l.mro_len(&s.as_ref()[pos])?;
            if len > best.1 {
                best = (k, len);
            }
        }
        out.push(best.0);
    }
    Ok(Some(out))
}

/// Signature `i` should be tried before `j`: it supercedes `j`, and if
/// they supercede each other the earlier one goes first.
pub fn edge<L, S>(l: &L, sigs: &[S], i: usize, j: usize) -> Result<bool, L::Error>
where
    L: Lattice,
    S: AsRef<[L::Ty]>,
{
    let (a, b) = (sigs[i].as_ref(), sigs[j].as_ref());
    if !supercedes(l, a, b)? {
        return Ok(false);
    }
    Ok(!supercedes(l, b, a)? || i < j)
}

/// The order to try `sigs` in, most specific first: a topological sort of
/// the [`edge`] relation, with signatures in the order SymPy visits them.
pub fn ordering<L, S>(l: &L, sigs: &[S]) -> Result<Result<Vec<usize>, Cycle>, L::Error>
where
    L: Lattice,
    S: AsRef<[L::Ty]>,
{
    let n = sigs.len();
    let mut out = vec![Vec::new(); n];
    for (i, succs) in out.iter_mut().enumerate() {
        for j in 0..n {
            if i != j && edge(l, sigs, i, j)? {
                succs.push(j);
            }
        }
    }
    // SymPy groups the edges by source, so sources come first, then the
    // signatures with no outgoing edge.
    let (mut keys, sinks): (Vec<usize>, Vec<usize>) = (0..n).partition(|&i| !out[i].is_empty());
    keys.extend(sinks);
    Ok(toposort(&out, &keys))
}

#[cfg(test)]
mod tests {
    use super::super::tests::Tree;
    use super::*;

    // A <- B: classes 0, 1 (child of 0); class 2 is unrelated.
    const A: usize = 0;
    const B: usize = 1;

    fn tree() -> Tree {
        Tree(vec![None, Some(0), None])
    }

    #[test]
    fn super_signature_longest_mro() {
        let t = tree();
        assert_eq!(
            super_signature(&t, &[vec![A, B], vec![B, A]]).unwrap(),
            Some(vec![1, 0])
        );
        assert_eq!(super_signature(&t, &[vec![A], vec![A, A]]).unwrap(), None);
    }
}
