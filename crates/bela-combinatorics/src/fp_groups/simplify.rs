//! Simplifying presentations (`simplify_presentation`,
//! `_simplify_relators`, `elimination_technique_1`).

use num_integer::Integer as _;

use crate::free_groups::Word;

fn dedup(ws: Vec<Word>) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    for w in ws {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

fn same_set(a: &[Word], b: &[Word]) -> bool {
    a.iter().all(|x| b.contains(x)) && b.iter().all(|x| a.contains(x))
}

fn sorted(mut ws: Vec<Word>) -> Vec<Word> {
    ws.sort_by(|a, b| a.cmp_sympy(b));
    ws
}

/// `_simplify_relators(rels)`.
pub fn simplify_relators(rels: &[Word]) -> Vec<Word> {
    let mut rels = rels.to_vec();
    if rels.is_empty() {
        return rels;
    }
    let mut exps: Vec<(Word, Word)> = Vec::new();
    for r in rels.iter_mut() {
        if r.0.len() == 1 {
            let (g0, e0) = r.0[0];
            let g = Word::generator(g0);
            let mut exp = e0.abs();
            if e0 < 0 {
                *r = r.inverse();
            }
            if let Some(e) = exps.iter_mut().find(|e| e.0 == g) {
                exp = exp.gcd(&e.1.0[0].1);
                e.1 = g.pow(exp);
            } else {
                let p = g.pow(exp);
                exps.push((g, p));
            }
        }
    }
    let one: Vec<Word> = exps.iter().map(|e| e.1.clone()).collect();
    let pairs: Vec<(Word, Option<Word>)> = one.iter().map(|w| (w.clone(), None)).collect();
    for r in rels.iter_mut() {
        if one.contains(r) {
            continue;
        }
        let mut rel = r.eliminate_nonempty_words(&pairs, true, true);
        let mut gens = rel.contains_generators();
        gens.sort_unstable();
        for gi in gens {
            let g = Word::generator(gi);
            if let Some(e) = exps.iter().find(|e| e.0 == g) {
                let exp = e.1.0.first().map_or(0, |s| s.1);
                let max_exp = num_integer::Integer::div_floor(&(exp + 1), &2);
                rel = rel.eliminate_nonempty_word(
                    &g.pow(max_exp),
                    Some(&g.pow(max_exp - exp)),
                    true,
                    true,
                );
                rel = rel.eliminate_nonempty_word(
                    &g.pow(-max_exp),
                    Some(&g.pow(-(max_exp - exp))),
                    true,
                    true,
                );
            }
        }
        *r = rel;
    }
    let mut rels: Vec<Word> = rels.iter().map(|r| r.identity_cyclic_reduction()).collect();
    rels.extend(one);
    let mut rels = sorted(dedup(rels));
    if let Some(p) = rels.iter().position(|r| r.is_identity()) {
        rels.remove(p);
    }
    rels
}

/// `elimination_technique_1(gens, rels, identity)`.
pub fn elimination_technique_1(gens: &[Word], rels: &[Word]) -> (Vec<Word>, Vec<Word>) {
    let rels = sorted(rels.to_vec());
    let mut redundant: Vec<(Word, Option<Word>)> = Vec::new();
    let mut redundant_rels: Vec<Word> = Vec::new();
    let mut used: Vec<u32> = Vec::new();
    for rel in &rels {
        let contained = rel.contains_generators();
        if redundant.iter().any(|(g, _)| contained.contains(&g.0[0].0)) {
            continue;
        }
        let mut contained = contained;
        contained.sort_unstable_by(|a, b| b.cmp(a));
        for gi in contained {
            let g = Word::generator(gi);
            if rel.generator_count(&g).unwrap_or(0) == 1 && !used.contains(&gi) {
                let k = rel.exponent_sum(&g).unwrap_or(0);
                let idx = rel.index_of(&g.pow(k)).unwrap_or(0) as i64;
                let n = rel.len() as i64;
                let bk = rel.subword(idx + 1, n, true).unwrap();
                let fw = rel.subword(0, idx, true).unwrap();
                let chi = bk.mul(&fw);
                for u in chi.contains_generators() {
                    if !used.contains(&u) {
                        used.push(u);
                    }
                }
                redundant.push((g, Some(chi.pow(-k))));
                redundant_rels.push(rel.clone());
                break;
            }
        }
    }
    let rels: Vec<Word> = rels
        .iter()
        .filter(|r| !redundant_rels.contains(r))
        .map(|r| {
            r.eliminate_nonempty_words(&redundant, true, true)
                .identity_cyclic_reduction()
        })
        .collect();
    let mut rels = dedup(rels);
    if let Some(p) = rels.iter().position(|r| r.is_identity()) {
        rels.remove(p);
    }
    let gens = gens
        .iter()
        .filter(|g| !redundant.iter().any(|(r, _)| r == *g))
        .cloned()
        .collect();
    (gens, rels)
}

/// `simplify_presentation(gens, rels, change_gens)`, on words of one
/// free group (the renaming of the generators for `change_gens` is the
/// caller's).
pub fn simplify_presentation(
    gens: &[Word],
    rels: &[Word],
    change_gens: bool,
) -> (Vec<Word>, Vec<Word>) {
    let mut gens = gens.to_vec();
    let mut rels = rels.to_vec();
    if gens.is_empty() {
        return (gens, rels);
    }
    let mut prev_gens: Vec<Word> = Vec::new();
    let mut prev_rels: Vec<Word> = Vec::new();
    while !same_set(&prev_rels, &rels) {
        prev_rels = rels.clone();
        while change_gens && !same_set(&prev_gens, &gens) {
            prev_gens = gens.clone();
            let (g, r) = elimination_technique_1(&gens, &rels);
            gens = g;
            rels = r;
        }
        rels = simplify_relators(&rels);
    }
    (gens, rels)
}
