use super::*;

// -- norms and expansion --------------------------------------------------------

fn max_coef(cs: impl Iterator<Item = Coef>, k: &Dom) -> Coef {
    cs.reduce(|a, b| if k.lt(&a, &b) { b } else { a })
        .unwrap_or_else(|| k.zero())
}

/// `dup_max_norm` and `dmp_max_norm`.
pub fn dup_max_norm(f: &[Coef], k: &Dom) -> Coef {
    max_coef(dup_abs(f, k).into_iter(), k)
}

pub fn dmp_max_norm(f: &Dmp, u: usize, k: &Dom) -> Coef {
    match f {
        Dmp::L(v) => dup_max_norm(v, k),
        Dmp::N(v) => max_coef(v.iter().map(|c| dmp_max_norm(c, u - 1, k)), k),
    }
}

/// `dup_l1_norm` and `dmp_l1_norm`.
pub fn dup_l1_norm(f: &[Coef], k: &Dom) -> Coef {
    if matches!(k, Dom::ZZ) {
        let mut sum = num_bigint::BigUint::default();
        for coefficient in f {
            if let Coef::Int(value) = coefficient {
                // Borrow magnitudes: no absolute-value copies and grow a
                // single accumulator rather than cloning it for each sum.
                sum += value.magnitude();
            } else {
                // Keep the generic behavior even for noncanonical input.
                return dup_abs(f, k).iter().fold(k.zero(), |a, b| k.add(&a, b));
            }
        }
        return Coef::Int(sum.into());
    }
    dup_abs(f, k).iter().fold(k.zero(), |a, b| k.add(&a, b))
}

pub fn dmp_l1_norm(f: &Dmp, u: usize, k: &Dom) -> Coef {
    match f {
        Dmp::L(v) => dup_l1_norm(v, k),
        Dmp::N(v) => v
            .iter()
            .fold(k.zero(), |a, c| k.add(&a, &dmp_l1_norm(c, u - 1, k))),
    }
}

/// `dup_l2_norm_squared` and `dmp_l2_norm_squared`.
pub fn dup_l2_norm_squared(f: &[Coef], k: &Dom) -> Coef {
    f.iter().fold(k.zero(), |a, c| k.add(&a, &k.mul(c, c)))
}

pub fn dmp_l2_norm_squared(f: &Dmp, u: usize, k: &Dom) -> Coef {
    match f {
        Dmp::L(v) => dup_l2_norm_squared(v, k),
        Dmp::N(v) => v.iter().fold(k.zero(), |a, c| {
            k.add(&a, &dmp_l2_norm_squared(c, u - 1, k))
        }),
    }
}

/// `dup_expand(polys, K)` and `dmp_expand(polys, u, K)`.
pub fn dup_expand(polys: &[Vec<Coef>], k: &Dom) -> Vec<Coef> {
    let Some((first, rest)) = polys.split_first() else {
        return vec![k.one()];
    };
    rest.iter().fold(first.clone(), |f, g| dup_mul(&f, g, k))
}

pub fn dmp_expand(polys: &[Dmp], u: usize, k: &Dom) -> Dmp {
    let Some((first, rest)) = polys.split_first() else {
        return dmp_one(u, k);
    };
    rest.iter().fold(first.clone(), |f, g| dmp_mul(&f, g, u, k))
}
