//! Strong generating sets of tensor symmetries: the dummy-index
//! symmetries (`dummy_sgs`), symmetric groups, direct products, and the
//! BSGS of a product of tensors (`tensor_gens`, `gens_products`).

use crate::group::{PermGroup, bsgs as gb, dict::Transversal};
use crate::perm::{self, Af};
use crate::{Error, Result};

/// The symmetry of a metric or of commuting tensors: 0 symmetric, 1
/// antisymmetric, `None` none.
pub type Sym = Option<i64>;

/// `dummy_sgs(dummies, sym, n)`: generators of the symmetries of the
/// dummy indices (pairs swapped by the metric's symmetry, pairs
/// exchanged), on `n` indices plus the two sign slots.
fn index_out_of_range() -> Error {
    Error {
        kind: crate::ErrorKind::Index,
        message: "list index out of range".into(),
    }
}

pub fn dummy_sgs(dummies: &[usize], sym: Sym, n: usize) -> Result<Vec<Af>> {
    if dummies.len() > n {
        return Err(Error::value("List too large"));
    }
    let mut res = Vec::new();
    if sym.is_some() {
        for &j in dummies.iter().step_by(2) {
            let mut a = perm::identity(n + 2);
            if sym == Some(1) {
                a[n] = n + 1;
                a[n + 1] = n;
            }
            // `a[j], a[j + 1] = a[j + 1], a[j]` of `list(range(n + 2))`.
            if j + 1 > n + 1 {
                return Err(index_out_of_range());
            }
            a.swap(j, j + 1);
            res.push(a);
        }
    }
    let upto = dummies.len().saturating_sub(3);
    for &j in dummies[..upto].iter().step_by(2) {
        // `a[j:j + 4] = a[j + 2], a[j + 3], a[j], a[j + 1]`.
        if j + 3 > n + 1 {
            return Err(index_out_of_range());
        }
        let mut a = perm::identity(n + 2);
        a[j] = j + 2;
        a[j + 1] = j + 3;
        a[j + 2] = j;
        a[j + 3] = j + 1;
        res.push(a);
    }
    Ok(res)
}

/// `perm_af_direct_product(gens1, gens2, signed)`.
pub fn perm_af_direct_product(gens1: &[Af], gens2: &[Af], signed: bool) -> Vec<Af> {
    try_perm_af_direct_product(gens1, gens2, signed).expect("nonempty generators")
}

/// [`perm_af_direct_product`], or None where SymPy's `gens[0]` fails
/// (`IndexError`): an empty generator list, or one too short to be signed.
pub fn try_perm_af_direct_product(gens1: &[Af], gens2: &[Af], signed: bool) -> Option<Vec<Af>> {
    let s = if signed { 2 } else { 0 };
    let n1 = gens1.first()?.len().checked_sub(s)?;
    let n2 = gens2.first()?.len().checked_sub(s)?;
    if gens1.iter().any(|g| g.len() < n1 + s) {
        return None;
    }
    let mut res = Vec::new();
    for g in gens1 {
        let mut a: Af = g[..n1].to_vec();
        a.extend(n1..n1 + n2);
        if signed {
            a.push(g[n1] + n2);
            a.push(g[n1 + 1] + n2);
        }
        res.push(a);
    }
    for g in gens2 {
        let mut a: Af = (0..n1).collect();
        a.extend(g.iter().map(|x| x + n1));
        res.push(a);
    }
    Some(res)
}

/// `bsgs_direct_product(base1, gens1, base2, gens2, signed)`.
pub fn bsgs_direct_product(
    base1: &[usize],
    gens1: &[Af],
    base2: &[usize],
    gens2: &[Af],
    signed: bool,
) -> (Vec<usize>, Vec<Af>) {
    try_bsgs_direct_product(base1, gens1, base2, gens2, signed).expect("nonempty generators")
}

/// [`bsgs_direct_product`], or None where SymPy fails with `IndexError`
/// (see [`try_perm_af_direct_product`]).
pub fn try_bsgs_direct_product(
    base1: &[usize],
    gens1: &[Af],
    base2: &[usize],
    gens2: &[Af],
    signed: bool,
) -> Option<(Vec<usize>, Vec<Af>)> {
    let s = if signed { 2 } else { 0 };
    let n1 = gens1.first()?.len().checked_sub(s)?;
    let mut base = base1.to_vec();
    base.extend(base2.iter().map(|x| x + n1));
    let gens = try_perm_af_direct_product(gens1, gens2, signed)?;
    let size = gens[0].len();
    let mut gens: Vec<Af> = gens.into_iter().filter(|h| !perm::is_identity(h)).collect();
    if gens.is_empty() {
        gens.push(perm::identity(size));
    }
    Some((base, gens))
}

/// `get_symmetric_group_sgs(n, antisym)`.
pub fn symmetric_group_sgs(n: usize, antisym: bool) -> (Vec<usize>, Vec<Af>) {
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    if n == 1 {
        return (Vec::new(), vec![perm::identity(3)]);
    }
    let gens = (0..n - 1)
        .map(|i| {
            let mut a = perm::identity(n);
            a.swap(i, i + 1);
            if antisym {
                a.extend([n + 1, n]);
            } else {
                a.extend([n, n + 1]);
            }
            a
        })
        .collect();
    ((0..n - 1).collect(), gens)
}

/// `riemann_bsgs`: the BSGS of the Riemann tensor's symmetries.
pub fn riemann_bsgs() -> (Vec<usize>, Vec<Af>) {
    let p = |c: &[&[i64]], size: i64| {
        perm::forms::from_cycles(
            &c.iter().map(|x| x.to_vec()).collect::<Vec<_>>(),
            Some(size),
        )
        .unwrap()
    };
    (
        vec![0, 2],
        vec![
            p(&[&[0, 1], &[4, 5]], 6),
            p(&[&[2, 3], &[4, 5]], 6),
            p(&[&[0, 2], &[1, 3]], 6),
        ],
    )
}

/// `get_transversals(base, gens)`, as array forms.
pub fn get_transversals(base: &[usize], gens: &[Af]) -> Vec<Transversal> {
    if base.is_empty() {
        return Vec::new();
    }
    let degree = gens[0].len();
    let stabs = gb::distribute_gens_by_base(base, gens, degree);
    gb::orbits_transversals_from_bsgs(base, &stabs).1
}

/// `_is_minimal_bsgs(base, gens)`.
pub fn is_minimal_bsgs(base: &[usize], gens: &[Af]) -> bool {
    let mut base1 = Vec::new();
    let mut sgs = gens.to_vec();
    let size = gens[0].len();
    for i in 0..size {
        if !sgs.iter().all(|h| h[i] == i) {
            base1.push(i);
            sgs.retain(|h| h[i] == i);
        }
    }
    base1 == base
}

/// `get_minimal_bsgs(base, gens)`: the BSGS of Schreier-Sims, if minimal.
pub fn get_minimal_bsgs(gens: &[Af]) -> Option<(Vec<usize>, Vec<Af>)> {
    let g = crate::group::series::group(gens.to_vec());
    let r = g.schreier_sims_incremental(&[], None);
    if !is_minimal_bsgs(&r.base, &r.strong_gens) {
        return None;
    }
    Some((r.base, r.strong_gens))
}

/// One tensor type of a product: its slot symmetry, the free indices of
/// each of its tensors, and the symmetry under exchanging them.
#[derive(Clone, Debug)]
pub struct TensorType {
    pub base: Vec<usize>,
    pub gens: Vec<Af>,
    pub free: Vec<Vec<usize>>,
    pub sym: Sym,
}

/// `tensor_gens(base, gens, list_free_indices, sym)`.
pub fn tensor_gens(t: &TensorType) -> (usize, Vec<usize>, Vec<Af>) {
    let (base, gens, lfree, sym) = (&t.base, &t.gens, &t.free, t.sym);
    if base.is_empty() && lfree.iter().filter(|f| f.is_empty()).count() < 2 {
        let size = lfree.len() * (gens[0].len() - 2) + 2;
        return (size, Vec::new(), vec![perm::identity(size)]);
    }
    let group = if lfree.iter().any(|f| !f.is_empty()) {
        Some(crate::group::series::group(gens.clone()))
    } else {
        None
    };
    let get_bsgs = |free: &[usize]| -> (Vec<usize>, Vec<Af>) {
        if free.is_empty() {
            return (base.clone(), gens.clone());
        }
        let g = group.as_ref().unwrap();
        let r = g.schreier_sims_incremental(free, None);
        let mut stab: Vec<Af> = r
            .strong_gens
            .into_iter()
            .filter(|h| free.iter().all(|&p| h[p] == p))
            .collect();
        if stab.is_empty() {
            stab.push(perm::identity(g.degree));
        }
        let h = crate::group::series::group(stab);
        let r = h.schreier_sims_incremental(&[], None);
        (r.base, r.strong_gens)
    };
    let mut no_free: Vec<Vec<usize>> = Vec::new();
    let mut size = gens[0].len();
    let id_len = size;
    let num_indices = size - 2;
    if lfree[0].is_empty() {
        no_free.push((0..num_indices).collect());
    }
    let (mut res_base, mut res_gens) = get_bsgs(&lfree[0]);
    for free in &lfree[1..] {
        let (b1, g1) = get_bsgs(free);
        let r = bsgs_direct_product(&res_base, &res_gens, &b1, &g1, true);
        res_base = r.0;
        res_gens = r.1;
        if free.is_empty() {
            no_free.push((size - 2..size - 2 + num_indices).collect());
        }
        size += num_indices;
    }
    let nr = size - 2;
    // SymPy compares with the identity of one tensor's size here.
    res_gens.retain(|h| !(h.len() == id_len && perm::is_identity(h)));
    if sym.is_none() || no_free.is_empty() {
        if res_gens.is_empty() {
            res_gens.push(perm::identity(id_len));
        }
        return (size, res_base, res_gens);
    }
    let mut base_comm = Vec::new();
    for w in no_free.windows(2) {
        let (ind1, ind2) = (&w[0], &w[1]);
        let mut a: Af = (0..ind1[0]).collect();
        a.extend(ind2);
        a.extend(ind1);
        base_comm.push(ind1[0]);
        a.extend(ind2[ind2.len() - 1] + 1..nr);
        if sym == Some(0) {
            a.extend([nr, nr + 1]);
        } else {
            a.extend([nr + 1, nr]);
        }
        res_gens.push(a);
    }
    for i in base_comm {
        if !res_base.contains(&i) {
            res_base.push(i);
        }
    }
    res_base.sort_unstable();
    if res_gens.is_empty() {
        res_gens.push(perm::identity(id_len));
    }
    (size, res_base, res_gens)
}

/// `gens_products(*v)`: the BSGS of the product of the tensor types.
pub fn gens_products(v: &[TensorType]) -> (usize, Vec<usize>, Vec<Af>) {
    let (_, mut res_base, mut res_gens) = tensor_gens(&v[0]);
    for t in &v[1..] {
        let (_, base, gens) = tensor_gens(t);
        let r = bsgs_direct_product(&res_base, &res_gens, &base, &gens, true);
        res_base = r.0;
        res_gens = r.1;
    }
    let size = res_gens[0].len();
    (size, res_base, res_gens)
}

/// The groups of a list of generators (used by the naive check).
pub fn group_of(gens: Vec<Af>) -> PermGroup {
    crate::group::series::group(gens)
}
