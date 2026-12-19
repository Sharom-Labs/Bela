//! The LRA theory with DPLL: conflict explanations name the literals that
//! were asserted, and SAT + LRA agrees with an exact brute force over the
//! cells of the line arrangement (T0447 F5).
use super::{BigRational, Boundary, LraSolver, Var};
use crate::sat::dpll2::SatSolver;

fn q(n: i64, d: i64) -> BigRational {
    BigRational::new(n.into(), d.into())
}

/// The columns: `x`, `y`, then the slack sums `x + y`, `x - y`, `x + 2y`.
const COLS: [(i64, i64); 5] = [(1, 0), (0, 1), (1, 1), (1, -1), (1, 2)];

fn solver(boundaries: Vec<(i64, Boundary)>) -> LraSolver {
    let mut a = vec![];
    for (r, &(cx, cy)) in COLS[2..].iter().enumerate() {
        let mut row = vec![q(0, 1); COLS.len()];
        row[0] = q(cx, 1);
        row[1] = q(cy, 1);
        row[2 + r] = q(-1, 1);
        a.push(row);
    }
    let names = ["x", "y", "_s1", "_s2", "_s3"];
    let vars = names.iter().map(|n| Var::new(n.to_string())).collect();
    LraSolver::new(a, 2, vars, boundaries)
}

/// `col > bound` (strict lower), `col <= bound`, ...
fn lower(col: usize, bound: i64, strict: bool) -> Boundary {
    Boundary::new(col, q(bound, 1), false, false, strict)
}

fn upper(col: usize, bound: i64, strict: bool) -> Boundary {
    Boundary::new(col, q(bound, 1), true, false, strict)
}

fn sorted(mut v: Vec<i64>) -> Vec<i64> {
    v.sort_unstable();
    v
}

fn lra_sat(clauses: Vec<Vec<i64>>, boundaries: Vec<(i64, Boundary)>) -> Option<Vec<i64>> {
    let n = boundaries.len();
    let mut s = SatSolver::new(clauses, n, Some(Box::new(solver(boundaries))));
    s.next_model()
}

#[test]
fn conflict_names_the_asserted_literal_of_a_shared_boundary() {
    // 1: x > 1, 2: x - 1 > 0 (the same boundary), 3: x <= 0
    let bs = vec![
        (1, lower(0, 1, true)),
        (2, lower(0, 1, true)),
        (3, upper(0, 0, false)),
    ];
    for lit in [1, 2] {
        let mut lra = solver(bs.clone());
        assert_eq!(lra.assert_lit(lit), None);
        let (sat, clause) = lra.assert_lit(3).expect("x > 1 and x <= 0 conflict");
        assert!(!sat);
        assert_eq!(sorted(clause), sorted(vec![-lit, -3]));
    }
    // the same through the simplex: x + y > 1 (1 or 2), x <= 0, y <= 0
    let bs = vec![
        (1, lower(2, 1, true)),
        (2, lower(2, 1, true)),
        (3, upper(0, 0, false)),
        (4, upper(1, 0, false)),
    ];
    for lit in [1, 2] {
        let mut lra = solver(bs.clone());
        for l in [lit, 3, 4] {
            assert_eq!(lra.assert_lit(l), None);
        }
        let (sat, clause) = lra.check();
        assert!(!sat);
        assert_eq!(sorted(clause), sorted(vec![-lit, -3, -4]));
    }
}

const NUMBERINGS: [[usize; 4]; 4] = [[0, 1, 2, 3], [3, 2, 1, 0], [1, 0, 3, 2], [2, 3, 0, 1]];

#[test]
fn equal_atoms_under_negation_and_disjunction_stay_satisfiable() {
    // `x >= 1 & (x < 1 | x > 1) & ~(1 - x > 0)`: x = 2 satisfies it. Atom
    // 4 (`1 - x > 0`) has the boundary of atom 2 (`x < 1`).
    let atoms = [
        upper(0, 1, true),  // x < 1
        lower(0, 1, true),  // x > 1
        lower(0, 1, false), // x >= 1
        upper(0, 1, true),  // 1 - x > 0
    ];
    // numberings that put either atom of each shared boundary last (the
    // old boundary lookup kept the last one)
    for p in NUMBERINGS {
        let enc = |i: usize| p[i] as i64 + 1;
        let bs: Vec<(i64, Boundary)> = (0..4).map(|i| (enc(i), atoms[i].clone())).collect();
        let clauses = vec![vec![enc(2)], vec![enc(0), enc(1)], vec![-enc(3)]];
        assert!(lra_sat(clauses, bs.clone()).is_some(), "numbering {p:?}");
        // `lra_satask(Q.positive(1 - x), Q.gt(x, 1) | Q.lt(x, 1))` was True
        let clauses = vec![vec![enc(0), enc(1)], vec![-enc(3)]];
        assert!(lra_sat(clauses, bs).is_some(), "numbering {p:?}");
    }
    // `x - 1 > 0 | x != 1` (`!=` as `x > 1 | x < 1`), asking `x > 0`:
    // `x = 1/2` and `x = -1` are models, so neither `x > 0` nor `x <= 0`
    // follows (`ask(Q.positive(x), Q.positive(x - 1) | Q.ne(x, 1))` was
    // True).
    for p in NUMBERINGS {
        let enc = |i: usize| p[i] as i64 + 1;
        let atoms = [
            lower(0, 1, true), // x - 1 > 0
            lower(0, 1, true), // x > 1
            upper(0, 1, true), // x < 1
            lower(0, 0, true), // x > 0
        ];
        let bs: Vec<(i64, Boundary)> = (0..4).map(|i| (enc(i), atoms[i].clone())).collect();
        let base = vec![vec![enc(0), enc(1), enc(2)]];
        for goal in [enc(3), -enc(3)] {
            let mut clauses = base.clone();
            clauses.push(vec![goal]);
            assert!(lra_sat(clauses, bs.clone()).is_some(), "{p:?} {goal}");
        }
    }
}

/// xorshift64*: a fixed, dependency-free stream of cases.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }

    fn chance(&mut self, k: u64, n: u64) -> bool {
        self.below(n) < k
    }
}

/// Whether the atom holds where its column has the value `v`.
fn holds(b: &Boundary, v: &BigRational) -> bool {
    if b.equality {
        *v == b.bound
    } else if b.upper == Some(true) {
        if b.strict {
            *v < b.bound
        } else {
            *v <= b.bound
        }
    } else if b.strict {
        *v > b.bound
    } else {
        *v >= b.bound
    }
}

/// Sample values of a coordinate given its critical values: the values,
/// the midpoints between them, and one beyond each end.
fn samples(mut crit: Vec<BigRational>) -> Vec<BigRational> {
    crit.sort();
    crit.dedup();
    if crit.is_empty() {
        return vec![q(0, 1)];
    }
    let one = q(1, 1);
    let mut out = vec![&crit[0] - &one];
    for (i, c) in crit.iter().enumerate() {
        out.push(c.clone());
        match crit.get(i + 1) {
            Some(d) => out.push((c + d) / q(2, 1)),
            None => out.push(c + &one),
        }
    }
    out
}

/// One point in every cell of the arrangement of the atoms' lines
/// `cx x + cy y = bound` (a cylindrical decomposition: between critical
/// x values the non-vertical lines keep their order in y), so the sign
/// pattern of every atom is realised by some point iff it is realisable.
fn cell_points(bs: &[Boundary]) -> Vec<(BigRational, BigRational)> {
    let lines: Vec<(BigRational, BigRational, BigRational)> = bs
        .iter()
        .map(|b| {
            let (cx, cy) = COLS[b.var];
            (q(cx, 1), q(cy, 1), b.bound.clone())
        })
        .collect();
    let zero = q(0, 1);
    let mut xs = vec![];
    for (i, (a1, b1, c1)) in lines.iter().enumerate() {
        if *b1 == zero {
            xs.push(c1 / a1);
        }
        for (a2, b2, c2) in &lines[i + 1..] {
            let det = a1 * b2 - a2 * b1;
            if det != zero {
                xs.push((c1 * b2 - c2 * b1) / det);
            }
        }
    }
    let mut pts = vec![];
    for x in samples(xs) {
        let ys = lines
            .iter()
            .filter(|(_, b, _)| *b != zero)
            .map(|(a, b, c)| (c - a * &x) / b)
            .collect();
        for y in samples(ys) {
            pts.push((x.clone(), y));
        }
    }
    pts
}

fn col_value(col: usize, x: &BigRational, y: &BigRational) -> BigRational {
    let (cx, cy) = COLS[col];
    x * q(cx, 1) + y * q(cy, 1)
}

/// The truth of each atom (numbered from 1) at each cell point.
fn truth_table(bs: &[Boundary]) -> Vec<Vec<bool>> {
    cell_points(bs)
        .iter()
        .map(|(x, y)| {
            bs.iter()
                .map(|b| holds(b, &col_value(b.var, x, y)))
                .collect()
        })
        .collect()
}

fn lit_true(row: &[bool], lit: i64) -> bool {
    row[lit.unsigned_abs() as usize - 1] == (lit > 0)
}

fn random_boundary(rng: &mut Rng, one_var: bool, with_eq: bool) -> Boundary {
    let col = if one_var {
        0
    } else {
        rng.below(COLS.len() as u64) as usize
    };
    let bound = q(rng.below(9) as i64 - 4, 2);
    let kind = rng.below(if with_eq { 5 } else { 4 });
    if kind == 4 {
        Boundary::new(col, bound, false, true, false)
    } else {
        Boundary::new(col, bound, kind < 2, false, kind % 2 == 0)
    }
}

#[test]
#[ignore = "nightly: 1000 random CNFs against the arrangement cells"]
fn lra_sat_agrees_with_the_arrangement_cells() {
    check_against_cells(0x9E37_79B9_7F4A_7C15, 1000);
}

/// `cases` random CNFs over linear atoms (many sharing a boundary): an
/// unsat answer, a model, and (without equalities) satisfiability agree
/// with the exact brute force over the arrangement's cells.
fn check_against_cells(seed: u64, cases: usize) {
    crate::test_support::install_subsystems();
    let mut rng = Rng(seed);
    for case in 0..cases {
        let one_var = rng.chance(1, 3);
        let with_eq = rng.chance(1, 4);
        let n = 2 + rng.below(4) as usize;
        let mut bs: Vec<Boundary> = vec![];
        for _ in 0..n {
            // often repeat a boundary: distinct atoms, one constraint
            if !bs.is_empty() && rng.chance(1, 3) {
                let k = rng.below(bs.len() as u64) as usize;
                bs.push(bs[k].clone());
            } else {
                bs.push(random_boundary(&mut rng, one_var, with_eq));
            }
        }
        let mut clauses: Vec<Vec<i64>> = vec![];
        for _ in 0..1 + rng.below(4) {
            let mut c = vec![];
            for _ in 0..1 + rng.below(3) {
                let v = 1 + rng.below(n as u64) as i64;
                let l = if rng.chance(1, 2) { v } else { -v };
                if !c.contains(&l) {
                    c.push(l);
                }
            }
            clauses.push(c);
        }
        let table = truth_table(&bs);
        let truth = table
            .iter()
            .any(|row| clauses.iter().all(|c| c.iter().any(|&l| lit_true(row, l))));
        let numbered: Vec<(i64, Boundary)> = bs
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, b)| (i as i64 + 1, b))
            .collect();
        let model = lra_sat(clauses.clone(), numbered);
        match &model {
            // unsat must be right: `ask` turns unsat into True or False
            None => assert!(!truth, "case {case}: {bs:?} {clauses:?} is satisfiable"),
            Some(m) => {
                // a negated equality is not asserted (SymPy's solver
                // leaves `!=` to the encoding), so a model with one may
                // be spurious; any other model is realised by a point
                let ne = m.iter().any(|&l| l < 0 && bs[(-l) as usize - 1].equality);
                if !ne {
                    assert!(
                        table.iter().any(|row| m.iter().all(|&l| lit_true(row, l))),
                        "case {case}: model {m:?} of {bs:?} {clauses:?} is not realisable"
                    );
                }
            }
        }
        if !with_eq {
            assert_eq!(model.is_some(), truth, "case {case}: {bs:?} {clauses:?}");
        }
    }
}
