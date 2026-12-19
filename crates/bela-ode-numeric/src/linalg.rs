//! Dense LU factorization with partial pivoting for the small systems of
//! the implicit method and of right-hand sides linear in the highest
//! derivatives.

/// Factor the row-major `n`×`n` matrix `a` in place. None when singular.
pub(crate) fn factor(a: &mut [f64], n: usize, pivots: &mut [usize]) -> Option<()> {
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i * n + k].abs().total_cmp(&a[j * n + k].abs()))?;
        let pivot = a[p * n + k];
        if pivot == 0.0 || !pivot.is_finite() {
            return None;
        }
        pivots[k] = p;
        if p != k {
            for j in 0..n {
                a.swap(k * n + j, p * n + j);
            }
        }
        for i in k + 1..n {
            let m = a[i * n + k] / pivot;
            a[i * n + k] = m;
            for j in k + 1..n {
                a[i * n + j] -= m * a[k * n + j];
            }
        }
    }
    Some(())
}

/// Solve `a x = b` in place with a factorization from [`factor`].
pub(crate) fn solve(a: &[f64], n: usize, pivots: &[usize], b: &mut [f64]) {
    for k in 0..n {
        b.swap(k, pivots[k]);
    }
    for k in 0..n {
        for i in k + 1..n {
            b[i] -= a[i * n + k] * b[k];
        }
    }
    for k in (0..n).rev() {
        for j in k + 1..n {
            b[k] -= a[k * n + j] * b[j];
        }
        b[k] /= a[k * n + k];
    }
}
