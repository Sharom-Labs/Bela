//! Finite presentations of permutation groups (SymPy's
//! `PermutationGroup.presentation`): a presentation of a subgroup on half
//! the generators, extended along the coset table of that subgroup until
//! the coset enumeration closes.

use num_bigint::BigInt;
use num_traits::One as _;

use super::Presentation;
use super::simplify::simplify_presentation;
use crate::coset_table::CosetTable;
use crate::coset_table::enumerate::Draft;
use crate::free_groups::Word;
use crate::group::PermGroup;
use crate::group::series::group;
use crate::perm::{self, Af};
use crate::{Error, Result};

/// A presentation of a permutation group: `None` for the trivial group
/// with one generator (SymPy returns the free group of rank 0).
pub type PermPresentation = Option<Presentation>;

/// The permutation a word in the generators `gens` stands for.
fn evaluate(w: &Word, gens: &[Af], degree: usize) -> Af {
    let mut p = perm::identity(degree);
    for l in w.letters() {
        let g = &gens[l.unsigned_abs() as usize - 1];
        let g = if l > 0 { g.clone() } else { perm::invert(g) };
        p = perm::mul(&p, &g);
    }
    p
}

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("x_{i}")).collect()
}

/// `G.presentation()`.
#[allow(clippy::needless_range_loop)]
pub fn presentation(g: &mut PermGroup) -> Result<PermPresentation> {
    let gens = g.gens.clone();
    let len_g = gens.len();
    if len_g == 1 {
        let order = perm::stats::order(&gens[0]);
        if order.is_one() {
            return Ok(None);
        }
        let o: i64 = order
            .try_into()
            .map_err(|_| Error::value("order too large"))?;
        return Ok(Some(Presentation::new(
            1,
            vec![Word::generator(0).pow(o)],
            vec!["x".into()],
        )));
    }
    let half: Vec<Af> = if g.order() > BigInt::from(20) {
        gens[..len_g.div_ceil(2)].to_vec()
    } else {
        Vec::new()
    };
    let mut h = group(half);
    let h_p = presentation(&mut h)?;
    let (len_h, h_rels) = match &h_p {
        Some(p) => (p.ngens, p.relators.clone()),
        None => (0, Vec::new()),
    };
    let c = g
        .coset_table(&mut h)?
        .ok_or_else(|| Error::type_("object of type 'NoneType' has no len()"))?;
    let n = c.len();
    let w = 2 * len_g;
    // `G_p`: the relators of H in the first generators.
    let mut g_rels: Vec<Word> = h_rels;
    let mut c_p = CosetTable::new(
        len_g,
        g_rels.clone(),
        Vec::new(),
        super::COSET_TABLE_MAX_LIMIT,
    );
    c_p.table = vec![vec![None; w]; n];
    let mut transversal: Vec<Word> = vec![Word::identity(); n];
    for i in 0..2 * len_h {
        c_p.table[0][i] = Some(0);
    }
    let mut gamma = 1;
    'fill: for alpha in 0..n {
        for x in 0..w {
            let beta = c[alpha][x];
            if beta == gamma {
                let letter = Word::generator((x / 2) as u32).pow(if x % 2 == 0 { 1 } else { -1 });
                transversal[beta] = transversal[alpha].mul(&letter);
                c_p.table[alpha][x] = Some(beta);
                c_p.table[beta][x ^ 1] = Some(alpha);
                gamma += 1;
                if gamma == n {
                    break 'fill;
                }
            }
        }
    }
    c_p.p = (0..n).collect();
    let (mut beta, mut x) = (0usize, 0usize);
    let degree = g.degree;
    while !c_p.is_complete() {
        while c_p.table[beta][x] == Some(c[beta][x]) {
            x = (x + 1) % w;
            if x == 0 {
                beta = (beta + 1) % n;
            }
        }
        let letter = Word::generator((x / 2) as u32).pow(if x % 2 == 0 { 1 } else { -1 });
        let mut new_rel = transversal[beta]
            .mul(&letter)
            .mul(&transversal[c[beta][x]].inverse());
        let p = evaluate(&new_rel, &gens, degree);
        let mut nxt = Word::identity();
        for s in h.generator_product(&p, true)? {
            // `T.invert(s)**-1`: `s` is a generator or the inverse of one.
            let x = match gens.iter().position(|q| *q == s) {
                Some(i) => Word::generator(i as u32),
                None => {
                    let si = perm::invert(&s);
                    let i = gens
                        .iter()
                        .position(|q| *q == si)
                        .ok_or_else(|| Error::value("KeyError: generator"))?;
                    Word::generator(i as u32).inverse()
                }
            };
            nxt = nxt.mul(&x.inverse());
        }
        new_rel = new_rel.mul(&nxt);
        // `_factor_group_by_rels(G_p, [new_rel])`.
        let mut rels = vec![new_rel.clone()];
        rels.extend(g_rels.iter().cloned());
        g_rels = Vec::new();
        for r in rels {
            if !g_rels.contains(&r) {
                g_rels.push(r);
            }
        }
        c_p.scan(0, &new_rel.letters(), None, true, false)?;
        let mut next = CosetTable::new(len_g, g_rels.clone(), Vec::new(), n);
        next.enumerate_c(
            Some(Draft {
                table: c_p.table.clone(),
                p: c_p.p.clone(),
                deduction_stack: c_p.deduction_stack.clone(),
            }),
            true,
        )?;
        if next.is_complete() {
            next.compress()?;
        }
        c_p = next;
    }
    let all: Vec<Word> = (0..len_g as u32).map(Word::generator).collect();
    let (gs, rels) = simplify_presentation(&all, &g_rels, false);
    if gs.is_empty() {
        return Ok(Some(Presentation::new(0, Vec::new(), Vec::new())));
    }
    Ok(Some(Presentation::new(len_g, rels, names(len_g))))
}
