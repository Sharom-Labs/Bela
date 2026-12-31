//! Classical polynomial systems, from their definitions.

/// Polynomials with integer coefficients: exponents and coefficient.
pub type System = Vec<Vec<(Vec<usize>, i64)>>;

fn monomial(n: usize, variables: &[usize]) -> Vec<usize> {
    let mut m = vec![0; n];
    for &v in variables {
        m[v] += 1;
    }
    m
}

fn collect(terms: Vec<(Vec<usize>, i64)>) -> Vec<(Vec<usize>, i64)> {
    let mut sum = std::collections::BTreeMap::new();
    for (m, c) in terms {
        *sum.entry(m).or_insert(0) += c;
    }
    sum.into_iter().filter(|t| t.1 != 0).collect()
}

/// `u_m = sum(u_i*u_(m-i))` for `m < n`, with `u_i = u_(-i)` and zero beyond
/// `n`, and `sum(u_i) = 1`: `n + 1` variables.
pub fn katsura(n: usize) -> System {
    let size = n + 1;
    let limit = n as i64;
    let mut system: System = (0..n)
        .map(|m| {
            let mut terms = vec![(monomial(size, &[m]), -1)];
            for i in -limit..=limit {
                let j = (m as i64 - i).unsigned_abs() as usize;
                if j <= n {
                    terms.push((monomial(size, &[i.unsigned_abs() as usize, j]), 1));
                }
            }
            collect(terms)
        })
        .collect();
    let mut last = vec![(vec![0; size], -1), (monomial(size, &[0]), 1)];
    last.extend((1..=n).map(|i| (monomial(size, &[i]), 2)));
    system.push(last);
    system
}

/// The sums of the products of `k` neighbours on a circle of `n` variables,
/// `k < n`, and the product of all less 1.
pub fn cyclic(n: usize) -> System {
    let mut system: System = (1..n)
        .map(|k| {
            let product = |i| {
                let factors: Vec<usize> = (i..i + k).map(|j| j % n).collect();
                (monomial(n, &factors), 1)
            };
            (0..n).map(product).collect()
        })
        .collect();
    system.push(vec![(vec![1; n], 1), (vec![0; n], -1)]);
    system
}

/// `(x_k + sum(x_i*x_(i+k)))*x_n = k` and `sum(x_i) = -1`, the sums over
/// variables before `x_n`.
pub fn eco(n: usize) -> System {
    let mut system: System = (1..n)
        .map(|k| {
            let mut terms = vec![(vec![0; n], -(k as i64)), (monomial(n, &[k - 1, n - 1]), 1)];
            terms.extend((1..n - k).map(|i| (monomial(n, &[i - 1, i + k - 1, n - 1]), 1)));
            terms
        })
        .collect();
    let mut last = vec![(vec![0; n], 1)];
    last.extend((0..n - 1).map(|i| (monomial(n, &[i]), 1)));
    system.push(last);
    system
}

/// `10*x_i*sum(x_j**2, j != i) - 11*x_i + 10`.
pub fn noon(n: usize) -> System {
    (0..n)
        .map(|i| {
            let mut terms = vec![(vec![0; n], 10), (monomial(n, &[i]), -11)];
            terms.extend(
                (0..n)
                    .filter(|&j| j != i)
                    .map(|j| (monomial(n, &[i, j, j]), 10)),
            );
            terms
        })
        .collect()
}
