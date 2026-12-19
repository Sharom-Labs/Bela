//! Product-tree Hensel lifting for the canonical integer factorizer.
//!
//! See von zur Gathen and Gerhard, *Modern Computer Algebra*, §15.5.
//! Each node's two factors and Bézout pair are initialized modulo p. Every
//! step raises m to a divisor q of m² with m | q, so there is no need to
//! lift beyond the requested p-adic precision at any node.

use super::*;
use crate::galoistools::Gf;

struct Pair {
    left: Tree,
    right: Tree,
    g: Dup,
    h: Dup,
    s: Dup,
    t: Dup,
}

enum Tree {
    Leaf,
    Branch(Box<Pair>),
}

impl Tree {
    fn build(p: u64, factors: &[Dup]) -> PResult<(Gf, Self)> {
        if let [f] = factors {
            return Ok((gf_from_int_poly(f, p), Self::Leaf));
        }
        let (a, b) = factors.split_at(factors.len() / 2);
        let (gp, left) = Self::build(p, a)?;
        let (hp, right) = Self::build(p, b)?;
        let (sp, tp, _) = gf_gcdex(&gp, &hp, p)?;
        let product = gf_mul(&gp, &hp, p);
        let centered = |f: &[u64]| gf_to_int_poly(f, p, true);
        Ok((
            product,
            Self::Branch(Box::new(Pair {
                left,
                right,
                g: centered(&gp),
                h: centered(&hp),
                s: centered(&sp),
                t: centered(&tp),
            })),
        ))
    }

    fn lift(self, target: Dup, moduli: &[Coef], factors: &mut Vec<Dup>) -> PResult<()> {
        let Self::Branch(pair) = self else {
            factors.push(target);
            return Ok(());
        };
        let Pair {
            left,
            right,
            mut g,
            mut h,
            mut s,
            mut t,
        } = *pair;
        let (last, partial) = moduli.split_last().expect("nontrivial lift");
        for q in partial {
            (g, h, s, t) = dup_zz_hensel_step_to(q, &target, &g, &h, &s, &t)?;
        }
        (g, h) = dup_zz_hensel_factors(last, &target, &g, &h, &s, &t)?;
        left.lift(g, moduli, factors)?;
        right.lift(h, moduli, factors)
    }
}

/// Lift the complete, monic and pairwise coprime modular factorization at
/// a good prime. The target is normalized only once at the root, so the
/// leaf factors need neither a modular inverse nor another reduction.
pub(super) fn lift(p: u64, f: &[Coef], factors: &[Dup], exponent: usize) -> PResult<Vec<Dup>> {
    #[cfg(test)]
    let _stage = stage_profile::span("hensel.lift_exact");
    if factors.is_empty() || exponent == 0 {
        return dup_zz_hensel_lift(p, f, factors, exponent);
    }
    if exponent == 1 {
        return Ok(factors.to_vec());
    }
    let prime = BigInt::from(p);
    let mut e = exponent;
    let mut moduli = vec![];
    while e > 1 {
        moduli.push(cz(prime.pow(e as u32)));
        e = e.div_ceil(2);
    }
    let q = &moduli[0];
    let inv = int_gcdex(z(&f[0]), z(q)).0;
    let f = dup_trunc(&dup_mul_ground(f, &cz(inv), &ZZ), q, &ZZ)?;
    moduli.reverse();
    let (_, tree) = Tree::build(p, factors)?;
    let mut answer = Vec::with_capacity(factors.len());
    tree.lift(f, &moduli, &mut answer)?;
    Ok(answer)
}
