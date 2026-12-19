//! Signature identity and implementation selection, independent of carriers.
//! Subclass checks stay the caller's live protocol; names never stand in for
//! class identity. Iterators are consumed in source order so nonmatches and
//! unvisited implementations are dropped at the original callback boundaries.

pub fn same<L, R>(left: &[L], right: &[R], identity: impl Fn(&L, &R) -> bool) -> bool {
    left.len() == right.len() && left.iter().zip(right).all(|(a, b)| identity(a, b))
}

pub fn distinct_indices<T, S: AsRef<[T]>>(
    signatures: &[S],
    identity: impl Fn(&T, &T) -> bool,
) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::with_capacity(signatures.len());
    for (index, signature) in signatures.iter().enumerate() {
        if !out
            .iter()
            .any(|&old| same(signatures[old].as_ref(), signature.as_ref(), &identity))
        {
            out.push(index);
        }
    }
    out
}

pub fn exact<'a, L: 'a, R>(
    signatures: impl IntoIterator<Item = &'a [L]>,
    types: &[R],
    identity: impl Fn(&L, &R) -> bool,
) -> Option<usize> {
    signatures
        .into_iter()
        .position(|signature| same(signature, types, &identity))
}

pub fn homogeneous<T>(signature: &[T], identity: impl Fn(&T, &T) -> bool) -> bool {
    !signature.is_empty() && signature.iter().all(|ty| identity(ty, &signature[0]))
}

pub fn matching<T, S, V, E>(
    ordered: impl IntoIterator<Item = (S, V)>,
    types: &[T],
    first: bool,
    mut subclass: impl FnMut(&T, &T) -> Result<bool, E>,
) -> Result<Vec<V>, E>
where
    S: AsRef<[T]>,
{
    let mut out = Vec::new();
    for (signature, implementation) in ordered {
        if !super::conflict::supercedes_by(types, signature.as_ref(), &mut subclass)? {
            continue;
        }
        out.push(implementation);
        if first {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    #[test]
    fn identity_is_not_display_name_or_subtyping() {
        let signatures = vec![vec![1, 2], vec![1], vec![1, 2], vec![], vec![]];
        assert_eq!(distinct_indices(&signatures, |a, b| a == b), vec![0, 1, 3]);
        assert_eq!(
            exact(signatures.iter().map(Vec::as_slice), &[1], |a, b| a == b),
            Some(1)
        );
        assert!(!homogeneous::<u8>(&[], |a, b| a == b));
        assert!(homogeneous(&[1, 1], |a, b| a == b));
    }
    #[test]
    fn matching_keeps_order_and_short_circuits_callbacks() {
        let mut calls = vec![];
        let ordered = vec![
            (vec![0], "wrong arity"),
            (vec![1, 3], "miss"),
            (vec![2, 2], "hit"),
            (vec![3, 3], "unvisited"),
        ];
        let result = matching(ordered, &[2, 2], true, |a, b| {
            calls.push((*a, *b));
            Ok::<_, Infallible>(a <= b)
        })
        .unwrap();
        assert_eq!(result, vec!["hit"]);
        assert_eq!(calls, vec![(2, 1), (2, 2), (2, 2)]);
    }

    #[test]
    fn nonmatching_implementations_drop_before_the_next_callback() {
        use std::{cell::RefCell, rc::Rc};
        struct Implementation(usize, Rc<RefCell<Vec<String>>>);
        impl Drop for Implementation {
            fn drop(&mut self) {
                self.1.borrow_mut().push(format!("drop:{}", self.0));
            }
        }
        let events = Rc::new(RefCell::new(vec![]));
        let ordered = (0..3).map(|index| (vec![index], Implementation(index, events.clone())));
        let result = matching(ordered, &[1], false, |candidate, target| {
            events.borrow_mut().push(format!("check:{target}"));
            Ok::<_, Infallible>(candidate == target)
        })
        .unwrap();
        assert_eq!(
            *events.borrow(),
            ["check:0", "drop:0", "check:1", "check:2", "drop:2"]
        );
        drop(result);
        assert_eq!(events.borrow().last().unwrap(), "drop:1");
    }
}
