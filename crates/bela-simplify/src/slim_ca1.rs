//! Adapter-independent helpers for the calculus-tail slimming unit.

/// Nonempty subsets of `range(n)` as indicator rows, in SymPy's order.
pub fn subsets(n: usize) -> Vec<Vec<i64>> {
    match n {
        0 => vec![],
        1 => vec![vec![1]],
        _ => {
            let b = subsets(n - 1);
            let mut out: Vec<Vec<i64>> = b.iter().map(|x| [x.as_slice(), &[0]].concat()).collect();
            let mut last = vec![0; n - 1];
            last.push(1);
            out.push(last);
            out.extend(b.iter().map(|x| [x.as_slice(), &[1]].concat()));
            out
        }
    }
}

#[cfg(test)]
#[path = "slim_ca1/tests.rs"]
mod tests;
