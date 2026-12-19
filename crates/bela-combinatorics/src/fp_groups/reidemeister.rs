//! Reidemeister-Schreier presentations of subgroups
//! (`reidemeister_presentation`, `define_schreier_generators`,
//! `reidemeister_relators`, `rewrite`).

use super::simplify::simplify_presentation;
use crate::Result;
use crate::coset_table::{CosetTable, col_letter};
use crate::free_groups::Word;

/// The Schreier generators of a standardized complete table: their names
/// (`x_alpha`), the table entries as words in them (SymPy's `P`), and,
/// for each, the element of the group it stands for.
pub struct Schreier {
    pub names: Vec<String>,
    pub pw: Vec<Vec<Option<Word>>>,
    pub elems: Vec<Word>,
}

#[derive(Clone)]
enum Entry {
    None,
    Identity,
    Name(usize),
    Word(Word),
}

/// `define_schreier_generators(C, homomorphism=True)`; `gen_names` are
/// the names of the group's generators.
pub fn define_schreier_generators(c: &CosetTable, gen_names: &[String]) -> Schreier {
    let w = c.width();
    let n = c.n();
    let mut p: Vec<Vec<Entry>> = vec![vec![Entry::None; w]; n];
    let mut names: Vec<String> = Vec::new();
    let mut elems: Vec<Word> = Vec::new();
    let mut tau: Vec<Option<Word>> = vec![None; c.table.len().max(n)];
    tau[0] = Some(Word::identity());
    let mut gamma = 1;
    for alpha in c.omega() {
        for x in 0..w {
            let beta = c.table[alpha][x];
            let xl = Word::from_letter(col_letter(x));
            if beta == Some(gamma) {
                let b = gamma;
                p[alpha][x] = Entry::Identity;
                p[b][x ^ 1] = Entry::Identity;
                gamma += 1;
                let t = tau[alpha].clone().unwrap_or_default().mul(&xl);
                tau[b] = Some(t);
            } else if x % 2 == 0 && matches!(p[alpha][x], Entry::None) {
                names.push(format!("{}_{}", gen_names[x / 2], alpha));
                p[alpha][x] = Entry::Name(names.len() - 1);
                let b = beta.unwrap_or(0);
                let t = tau[alpha]
                    .clone()
                    .unwrap_or_default()
                    .mul(&xl)
                    .mul(&tau[b].clone().unwrap_or_default().inverse());
                elems.push(t);
            }
        }
    }
    for i in 0..p.len() {
        for j in 0..w {
            match p[i][j].clone() {
                Entry::Identity => p[i][j] = Entry::Word(Word::identity()),
                Entry::Name(k) => {
                    let r = Word::generator(k as u32);
                    p[i][j] = Entry::Word(r.clone());
                    if let Some(beta) = c.table[i][j] {
                        p[beta][j + 1] = Entry::Word(r.inverse());
                    }
                }
                _ => {}
            }
        }
    }
    let pw = p
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|e| match e {
                    Entry::Word(w) => Some(w),
                    _ => None,
                })
                .collect()
        })
        .collect();
    Schreier { names, pw, elems }
}

/// `rewrite(C, alpha, w)`: the word `w` read from coset `alpha` in the
/// Schreier generators.
pub fn rewrite(c: &CosetTable, pw: &[Vec<Option<Word>>], alpha: usize, w: &Word) -> Word {
    let mut v = Word::identity();
    let mut alpha = alpha;
    for l in w.letters() {
        let col = crate::coset_table::col(l);
        v = v.mul(pw[alpha][col].as_ref().unwrap_or(&Word::identity()));
        alpha = c.table[alpha][col].unwrap_or(0);
    }
    v
}

/// `reidemeister_relators(C)`: the relators in the Schreier generators,
/// with the generators of order 1 eliminated and cyclic conjugates
/// dropped; returns the remaining generators (as words) and relators.
pub fn reidemeister_relators(c: &CosetTable, s: &Schreier) -> (Vec<Word>, Vec<Word>) {
    let n = c.n();
    let mut rels: Vec<Word> = Vec::new();
    for r in &c.relators {
        for coset in 0..n {
            rels.push(rewrite(c, &s.pw, coset, r));
        }
    }
    let mut order_1: Vec<Word> = Vec::new();
    for r in &rels {
        if r.len() == 1 && !order_1.contains(r) {
            order_1.push(r.clone());
        }
    }
    let pairs: Vec<(Word, Option<Word>)> = order_1.iter().map(|w| (w.clone(), None)).collect();
    let mut rels: Vec<Word> = rels
        .into_iter()
        .filter(|r| !order_1.contains(r))
        .map(|r| r.eliminate_nonempty_words(&pairs, true, true))
        .collect();
    let gens: Vec<Word> = (0..s.names.len() as u32)
        .map(Word::generator)
        .filter(|g| !(order_1.contains(g) || order_1.contains(&g.inverse())))
        .collect();
    let mut i = 0;
    while i < rels.len() {
        let w = rels[i].clone();
        let mut j = i + 1;
        while j < rels.len() {
            if w.is_cyclic_conjugate(&rels[j]) {
                rels.remove(j);
            } else {
                j += 1;
            }
        }
        i += 1;
    }
    (gens, rels)
}

/// The result of `reidemeister_presentation`: the names of all the
/// Schreier generators, the indices of the remaining ones, the relators
/// in them (indices into `names`), and the group elements of the
/// remaining generators.
pub struct Presentation {
    pub names: Vec<String>,
    pub gens: Vec<u32>,
    pub rels: Vec<Word>,
    pub elems: Vec<Word>,
}

/// `reidemeister_presentation(fp_grp, H, C)` from a complete coset table
/// `c` (compressed and standardized here).
pub fn reidemeister_presentation(c: &mut CosetTable, gen_names: &[String]) -> Result<Presentation> {
    c.compress()?;
    c.standardize()?;
    let s = define_schreier_generators(c, gen_names);
    c.pw = s.pw.clone();
    let (gens, rels) = reidemeister_relators(c, &s);
    let (gens, rels) = simplify_presentation(&gens, &rels, true);
    let gi: Vec<u32> = gens.iter().map(|g| g.0[0].0).collect();
    let elems = gi.iter().map(|&i| s.elems[i as usize].clone()).collect();
    Ok(Presentation {
        names: s.names,
        gens: gi,
        rels,
        elems,
    })
}
