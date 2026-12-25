//! Permutations in array form (SymPy's `_af_*` helpers and the methods of
//! `Permutation`), split by concept: construction from cycles
//! ([`cycle`]), the cyclic forms ([`forms`]), ranking and the orderings
//! ([`rank`]), the remaining statistics ([`stats`]) and the LaTeX form
//! ([`print`]).

pub mod cycle;
pub mod forms;
pub mod print;
pub mod rank;
pub mod stats;

/// A permutation in array form.
pub type Af = Vec<usize>;

/// `rmul(a, b)`: `[a[b[i]] for i]`, the permutation `b` then `a`
/// (SymPy's `_af_rmul`).
pub fn rmul(a: &[usize], b: &[usize]) -> Af {
    b.iter().map(|&i| a[i]).collect()
}

/// `_af_rmuln(*abc)`: `abc[0][abc[1][...abc[-1][i]]]`.
pub fn rmuln(perms: &[&[usize]]) -> Af {
    match perms.len() {
        0 => Vec::new(),
        1 => perms[0].to_vec(),
        _ => {
            let last = perms[perms.len() - 1];
            last.iter()
                .map(|&i| perms[..perms.len() - 1].iter().rev().fold(i, |x, p| p[x]))
                .collect()
        }
    }
}

/// `_af_rmuln`, `None` where Python would index out of range.
pub fn try_rmuln(perms: &[&[usize]]) -> Option<Af> {
    let (last, rest) = perms.split_last()?;
    last.iter()
        .map(|&i| rest.iter().rev().try_fold(i, |x, p| p.get(x).copied()))
        .collect()
}

/// `a` and `b` as permutations of the same points: those past the end of the
/// shorter one are fixed.
pub fn same_degree(a: &[usize], b: &[usize]) -> (Af, Af) {
    let n = a.len().max(b.len());
    let extend = |p: &[usize]| p.iter().copied().chain(p.len()..n).collect();
    (extend(a), extend(b))
}

/// `_af_invert`.
pub fn invert(a: &[usize]) -> Af {
    let mut inv = vec![0; a.len()];
    for (i, &ai) in a.iter().enumerate() {
        inv[ai] = i;
    }
    inv
}

/// `_af_pow(a, n)`.
pub fn pow(a: &[usize], n: i64) -> Af {
    if n == 0 {
        return (0..a.len()).collect();
    }
    if n < 0 {
        return pow(&invert(a), n.unsigned_abs() as i64);
    }
    let mut n = n as u64;
    let mut base = a.to_vec();
    let mut b: Af = (0..a.len()).collect();
    while n > 0 {
        if n & 1 == 1 {
            b = rmul(&b, &base);
        }
        n >>= 1;
        if n > 0 {
            base = rmul(&base, &base);
        }
    }
    b
}

/// `_af_pow(a, n)` for an exponent of any size, cycle by cycle.
pub fn pow_big(a: &[usize], n: &num_bigint::BigInt) -> Af {
    use num_integer::Integer as _;
    use num_traits::ToPrimitive as _;
    let mut b: Af = (0..a.len()).collect();
    let mut seen = vec![false; a.len()];
    for start in 0..a.len() {
        let mut cycle = vec![];
        let mut i = start;
        while !seen[i] {
            seen[i] = true;
            cycle.push(i);
            i = a[i];
        }
        if cycle.len() > 1 {
            let shift = n.mod_floor(&cycle.len().into()).to_usize();
            let shift = shift.expect("less than the length of the cycle");
            for (k, &i) in cycle.iter().enumerate() {
                b[i] = cycle[(k + shift) % cycle.len()];
            }
        }
    }
    b
}

/// `_af_parity`: 0 for an even permutation, 1 for an odd one.
pub fn parity(a: &[usize]) -> usize {
    let n = a.len();
    let mut seen = vec![false; n];
    let mut c = 0;
    for j in 0..n {
        if !seen[j] {
            c += 1;
            seen[j] = true;
            let mut i = j;
            while a[i] != j {
                i = a[i];
                seen[i] = true;
            }
        }
    }
    (n - c) % 2
}

/// `_af_commutes_with` (which, as SymPy's, skips the last point).
pub fn commutes_with(a: &[usize], b: &[usize]) -> bool {
    (0..a.len().saturating_sub(1)).all(|i| a[b[i]] == b[a[i]])
}

/// Whether `a` is the identity.
pub fn is_identity(a: &[usize]) -> bool {
    a.iter().enumerate().all(|(i, &x)| i == x)
}

/// The identity of degree `n`.
pub fn identity(n: usize) -> Af {
    (0..n).collect()
}

/// `p*q` of `Permutation.__mul__`: `q` after `p`, the shorter one
/// extended by fixed points.
pub fn mul(p: &[usize], q: &[usize]) -> Af {
    if q.is_empty() {
        return p.to_vec();
    }
    let mut b = q.to_vec();
    b.extend(b.len()..p.len());
    let mut out: Af = p.iter().map(|&i| b[i]).collect();
    out.extend_from_slice(&b[p.len().min(b.len())..]);
    out
}

/// `h^p` conjugation of `Permutation.__xor__` (`~h*p*h`), for equal sizes.
pub fn conjugate(p: &[usize], h: &[usize]) -> Af {
    let mut a = vec![0; p.len()];
    for i in 0..p.len() {
        a[h[i]] = h[p[i]];
    }
    a
}

/// `self.commutator(x)` for equal sizes.
pub fn commutator(a: &[usize], b: &[usize]) -> Af {
    let (inva, invb) = (invert(a), invert(b));
    invb.iter().map(|&i| a[b[inva[i]]]).collect()
}

/// `mul_inv`: `~self*other` composed as `_af_rmul(~self, other)`.
pub fn mul_inv(a: &[usize], b: &[usize]) -> Af {
    rmul(&invert(a), b)
}
