//! The named groups (`sympy.combinatorics.named_groups`) with the
//! properties SymPy presets on them, direct products, and the Rubik's
//! cube generators (`sympy.combinatorics.generators`).

use num_bigint::BigInt;

use super::PermGroup;
use crate::perm::{self, Af};

fn new(gens: Vec<Af>, dups: bool) -> PermGroup {
    PermGroup::from_gens(PermGroup::normalize_gens(gens, dups, None))
}

/// `set_symmetric_group_properties(G, n, degree)`.
pub fn set_symmetric_properties(g: &mut PermGroup, n: usize, degree: usize) {
    g.is_abelian = Some(n < 3);
    g.is_nilpotent = Some(n < 3);
    g.is_solvable = Some(n < 5);
    g.degree = degree;
    g.is_transitive = Some(true);
    g.is_dihedral = Some(n == 2 || n == 3);
}

/// `set_alternating_group_properties(G, n, degree)`.
pub fn set_alternating_properties(g: &mut PermGroup, n: usize, degree: usize) {
    if n < 3 {
        g.order = Some(BigInt::from(1));
    }
    g.is_abelian = Some(n < 4);
    g.is_nilpotent = Some(n < 4);
    g.is_solvable = Some(n < 5);
    g.degree = degree;
    g.is_transitive = Some(n != 2);
    g.is_dihedral = Some(false);
}

fn rotation(n: usize) -> Af {
    let mut a: Af = (1..n).collect();
    a.push(0);
    a
}

pub fn symmetric_group(n: usize) -> PermGroup {
    let mut g = match n {
        0 | 1 => new(vec![vec![0]], true),
        2 => new(vec![vec![1, 0]], true),
        _ => {
            let mut t = perm::identity(n);
            t.swap(0, 1);
            new(vec![rotation(n), t], true)
        }
    };
    set_symmetric_properties(&mut g, n, n);
    g.is_sym = Some(true);
    g
}

pub fn cyclic_group(n: usize) -> PermGroup {
    let mut g = new(vec![rotation(n)], true);
    g.is_abelian = Some(true);
    g.is_nilpotent = Some(true);
    g.is_solvable = Some(true);
    g.degree = n;
    g.is_transitive = Some(true);
    g.order = Some(BigInt::from(n));
    g.is_dihedral = Some(n == 2);
    g
}

pub fn dihedral_group(n: usize) -> PermGroup {
    if n == 1 {
        return new(vec![vec![1, 0]], true);
    }
    if n == 2 {
        return new(
            vec![vec![1, 0, 3, 2], vec![2, 3, 0, 1], vec![3, 2, 1, 0]],
            true,
        );
    }
    let mut rev = perm::identity(n);
    rev.reverse();
    let mut g = new(vec![rotation(n), rev], true);
    g.is_nilpotent = Some(n & (n.wrapping_sub(1)) == 0);
    g.is_dihedral = Some(true);
    g.is_abelian = Some(false);
    g.is_solvable = Some(true);
    g.degree = n;
    g.is_transitive = Some(true);
    g.order = Some(BigInt::from(2 * n));
    g
}

pub fn alternating_group(n: usize) -> PermGroup {
    if n == 1 || n == 2 {
        let mut g = new(vec![perm::identity(n)], true);
        set_alternating_properties(&mut g, n, n);
        g.is_alt = Some(true);
        return g;
    }
    let mut gen1 = perm::identity(n);
    gen1[..3].copy_from_slice(&[1, 2, 0]);
    let gen2: Af = if n % 2 == 1 {
        rotation(n)
    } else {
        let mut b = vec![0];
        b.extend(2..n);
        b.push(1);
        b
    };
    let gens = if gen1 == gen2 {
        vec![gen1]
    } else {
        vec![gen1, gen2]
    };
    let mut g = new(gens, false);
    set_alternating_properties(&mut g, n, n);
    g.is_alt = Some(true);
    g
}

/// `DirectProduct(*groups)`.
pub fn direct_product(groups: &[&PermGroup]) -> PermGroup {
    let total_degree: usize = groups.iter().map(|g| g.degree).sum();
    let mut gens: Vec<Af> = Vec::new();
    let mut offset = 0;
    for g in groups {
        for x in &g.gens {
            // `array_gens[j][offset:offset + degree] = [v + offset for v in gen]`:
            // a slice assignment, so a generator longer or shorter than its
            // group's degree (`CyclicGroup(0)` has degree 0 and `[0]`) grows
            // or shrinks the list as in Python.
            let mut a = perm::identity(total_degree);
            let start = offset.min(a.len());
            let end = (offset + g.degree).min(a.len());
            a.splice(start..end, x.iter().map(|&v| v + offset));
            gens.push(a);
        }
        offset += g.degree;
    }
    let mut uniq: Vec<Af> = Vec::new();
    for x in gens {
        if !uniq.contains(&x) {
            uniq.push(x);
        }
    }
    new(uniq, false)
}

/// `AbelianGroup(*cyclic_orders)`.
pub fn abelian_group(orders: &[usize]) -> PermGroup {
    let cs: Vec<PermGroup> = orders.iter().map(|&n| cyclic_group(n)).collect();
    let refs: Vec<&PermGroup> = cs.iter().collect();
    let mut g = direct_product(&refs);
    g.is_abelian = Some(true);
    g.degree = orders.iter().sum();
    g.order = Some(orders.iter().fold(BigInt::from(1), |acc, &n| acc * n));
    g
}

/// `G*H` for groups: the direct product on disjoint points.
pub fn group_product(g: &PermGroup, h: &PermGroup) -> PermGroup {
    let (n1, n2) = (g.degree, h.degree);
    let mut gens: Vec<Af> = Vec::new();
    for x in &g.gens {
        let mut a = x.clone();
        a.extend(n1..n1 + n2);
        gens.push(a);
    }
    for x in &h.gens {
        let mut a: Af = (0..n1).collect();
        a.extend(x.iter().map(|v| v + n1));
        gens.push(a);
    }
    new(gens, true)
}

/// `rubik_cube_generators()`: the 3x3x3 cube's face turns on 48 points.
pub fn rubik_cube_generators() -> Vec<Af> {
    let a: [&[[usize; 4]]; 6] = [
        &[
            [1, 3, 8, 6],
            [2, 5, 7, 4],
            [9, 33, 25, 17],
            [10, 34, 26, 18],
            [11, 35, 27, 19],
        ],
        &[
            [9, 11, 16, 14],
            [10, 13, 15, 12],
            [1, 17, 41, 40],
            [4, 20, 44, 37],
            [6, 22, 46, 35],
        ],
        &[
            [17, 19, 24, 22],
            [18, 21, 23, 20],
            [6, 25, 43, 16],
            [7, 28, 42, 13],
            [8, 30, 41, 11],
        ],
        &[
            [25, 27, 32, 30],
            [26, 29, 31, 28],
            [3, 38, 43, 19],
            [5, 36, 45, 21],
            [8, 33, 48, 24],
        ],
        &[
            [33, 35, 40, 38],
            [34, 37, 39, 36],
            [3, 9, 46, 32],
            [2, 12, 47, 29],
            [1, 14, 48, 27],
        ],
        &[
            [41, 43, 48, 46],
            [42, 45, 47, 44],
            [14, 22, 30, 38],
            [15, 23, 31, 39],
            [16, 24, 32, 40],
        ],
    ];
    a.iter()
        .map(|cycles| {
            let cs: Vec<Vec<i64>> = cycles
                .iter()
                .map(|c| c.iter().map(|&i| i as i64 - 1).collect())
                .collect();
            perm::forms::from_cycles(&cs, Some(48)).unwrap()
        })
        .collect()
}

/// `rubik(n)`: generators of the n x n x n cube group (the slice turns
/// from three sides, sparing the last plane of each).
pub fn rubik(n: usize) -> Vec<Af> {
    let mut cube = Cube::new(n);
    let mut g = Vec::new();
    for i in 0..n - 1 {
        cube.fcw(i, 1);
        g.push(cube.perm());
        cube.fcw(i, 3);
    }
    cube.ucw(1);
    for i in 0..n - 1 {
        cube.fcw(i, 1);
        cube.ucw(3);
        g.push(cube.perm());
        cube.ucw(1);
        cube.fcw(i, 3);
    }
    cube.ucw(3);
    cube.big_fcw(1);
    cube.ucw(3);
    cube.big_fcw(3);
    for i in 0..n - 1 {
        cube.fcw(i, 1);
        cube.big_fcw(1);
        cube.ucw(1);
        cube.big_fcw(3);
        g.push(cube.perm());
        cube.big_fcw(1);
        cube.ucw(3);
        cube.big_fcw(3);
        cube.fcw(i, 3);
    }
    g
}

/// Faces in the order U, F, R, B, L, D; each an n x n row-major grid.
struct Cube {
    n: usize,
    faces: [Vec<usize>; 6],
}

const U: usize = 0;
const F: usize = 1;
const R: usize = 2;
const B: usize = 3;
const L: usize = 4;
const D: usize = 5;

impl Cube {
    fn new(n: usize) -> Cube {
        let faces = std::array::from_fn(|f| (f * n * n..(f + 1) * n * n).collect());
        Cube { n, faces }
    }

    fn at(&self, f: usize, r: usize, c: usize) -> usize {
        self.faces[f][r * self.n + c]
    }

    fn col(&self, f: usize, c: usize) -> Vec<usize> {
        (0..self.n).map(|r| self.at(f, r, c)).collect()
    }

    fn row(&self, f: usize, r: usize) -> Vec<usize> {
        (0..self.n).map(|c| self.at(f, r, c)).collect()
    }

    fn set_col(&mut self, f: usize, c: usize, s: &[usize]) {
        let n = self.n;
        for (r, &v) in s.iter().enumerate() {
            self.faces[f][r * n + c] = v;
        }
    }

    fn set_row(&mut self, f: usize, r: usize, s: &[usize]) {
        let n = self.n;
        self.faces[f][r * n..(r + 1) * n].copy_from_slice(s);
    }

    /// `cw(F, r)`: turn one face clockwise `r` times.
    fn cw(&mut self, f: usize, times: usize) {
        let n = self.n;
        for _ in 0..times {
            let mut rv = Vec::with_capacity(n * n);
            for c in 0..n {
                for r in (0..n).rev() {
                    rv.push(self.at(f, r, c));
                }
            }
            self.faces[f] = rv;
        }
    }

    /// `fcw(i, r)`: turn plane `i` from the front clockwise.
    fn fcw(&mut self, i: usize, times: usize) {
        let n = self.n;
        for _ in 0..times {
            if i == 0 {
                self.cw(F, 1);
            }
            let i1 = i + 1;
            // getr(L, i1) is column n - i1; getu(D, i1) row i1 - 1; getl(R,
            // i1) column i1 - 1; getd(U, i1) row n - i1.
            let temp = self.col(L, n - i1);
            let du = self.row(D, i1 - 1);
            self.set_col(L, n - i1, &du);
            let mut rl = self.col(R, i1 - 1);
            rl.reverse();
            self.set_row(D, i1 - 1, &rl);
            let ud = self.row(U, n - i1);
            self.set_col(R, i1 - 1, &ud);
            let mut t = temp;
            t.reverse();
            self.set_row(U, n - i1, &t);
        }
    }

    /// `FCW(r)`: turn the whole cube from the front.
    fn big_fcw(&mut self, times: usize) {
        for _ in 0..times {
            self.cw(F, 1);
            self.cw(B, 3);
            self.cw(U, 1);
            let t = self.faces[U].clone();
            self.cw(L, 1);
            self.faces[U] = self.faces[L].clone();
            self.cw(D, 1);
            self.faces[L] = self.faces[D].clone();
            self.cw(R, 1);
            self.faces[D] = self.faces[R].clone();
            self.faces[R] = t;
        }
    }

    /// `UCW(r)`: turn the whole cube from the top.
    fn ucw(&mut self, times: usize) {
        for _ in 0..times {
            self.cw(U, 1);
            self.cw(D, 3);
            let t = self.faces[F].clone();
            self.faces[F] = self.faces[R].clone();
            self.faces[R] = self.faces[B].clone();
            self.faces[B] = self.faces[L].clone();
            self.faces[L] = t;
        }
    }

    fn perm(&self) -> Af {
        self.faces.iter().flatten().copied().collect()
    }
}

/// `cyclic(n)`: the rotations of `0..n`, in SymPy's order.
pub fn cyclic_elements(n: usize) -> Vec<Af> {
    let mut g: Af = perm::identity(n);
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(g.clone());
        g.rotate_left(1.min(n));
    }
    out
}

/// `dihedral(n)`: the rotations and reflections, in SymPy's order.
pub fn dihedral_elements(n: usize) -> Vec<Af> {
    match n {
        1 => vec![vec![0, 1], vec![1, 0]],
        2 => vec![
            vec![0, 1, 2, 3],
            vec![1, 0, 3, 2],
            vec![2, 3, 0, 1],
            vec![3, 2, 1, 0],
        ],
        _ => {
            let mut g: Af = perm::identity(n);
            let mut out = Vec::with_capacity(2 * n);
            for _ in 0..n {
                out.push(g.clone());
                let mut r = g.clone();
                r.reverse();
                out.push(r);
                g.rotate_left(1.min(n));
            }
            out
        }
    }
}
