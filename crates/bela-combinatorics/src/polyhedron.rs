//! Polyhedra (SymPy's `combinatorics/polyhedron.py`): the canonical form
//! of a face, edges, rotations of the corners, and the five Platonic
//! solids with their rotation groups (the octahedron's and icosahedron's
//! derived from their duals, as `_pgroup_calcs` does).

use crate::perm::{self, Af};

/// `minlex(seq, directed=False)`: the positions of `seq` giving its
/// smallest rotation, read forwards or backwards (forwards on ties).
pub fn minlex_undirected<K: Ord>(keys: &[K]) -> Vec<usize> {
    let n = keys.len();
    if n == 0 {
        return Vec::new();
    }
    let best_rotation = |idx: &[usize]| -> Vec<usize> {
        let mut best: Option<Vec<usize>> = None;
        for s in 0..n {
            let cand: Vec<usize> = (0..n).map(|i| idx[(s + i) % n]).collect();
            let better = match &best {
                None => true,
                Some(b) => cand
                    .iter()
                    .map(|&i| &keys[i])
                    .lt(b.iter().map(|&i| &keys[i])),
            };
            if better {
                best = Some(cand);
            }
        }
        best.unwrap()
    };
    let fwd: Vec<usize> = (0..n).collect();
    let rev: Vec<usize> = (0..n).rev().collect();
    let a = best_rotation(&fwd);
    let b = best_rotation(&rev);
    if b.iter().map(|&i| &keys[i]).lt(a.iter().map(|&i| &keys[i])) {
        b
    } else {
        a
    }
}

/// The edges of the faces: each pair of neighbouring corners, sorted, in
/// the order first met.
pub fn edges(faces: &[Vec<i64>]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    for f in faces {
        let n = f.len();
        for i in 0..n {
            let (a, b) = (f[i], f[(i + n - 1) % n]);
            let e = (a.min(b), a.max(b));
            if !out.contains(&e) {
                out.push(e);
            }
        }
    }
    out
}

/// A solid: its faces and the permutations of its rotation group.
pub struct Solid {
    pub corners: usize,
    pub faces: Vec<Vec<usize>>,
    pub pgroup: Vec<Af>,
}

fn cyc(cycles: &[&[i64]]) -> Af {
    let cs: Vec<Vec<i64>> = cycles.iter().map(|c| c.to_vec()).collect();
    perm::forms::from_cycles(&cs, None).unwrap()
}

/// `_pgroup_of_double(polyh, ordered_faces, pgroup)`: the rotations of
/// the dual solid, whose corners are the faces.
fn pgroup_of_double(ordered_faces: &[Vec<usize>], pgroup: &[Af]) -> Vec<Af> {
    let n = ordered_faces[0].len();
    let flat: Vec<usize> = ordered_faces.iter().flatten().copied().collect();
    pgroup
        .iter()
        .map(|p| {
            let c: Vec<usize> = flat.iter().map(|&j| p[j]).collect();
            c.chunks(n)
                .map(|f| {
                    let canon: Vec<usize> = minlex_undirected(f).iter().map(|&i| f[i]).collect();
                    ordered_faces.iter().position(|g| *g == canon).unwrap()
                })
                .collect()
        })
        .collect()
}

fn faces(fs: &[&[usize]]) -> Vec<Vec<usize>> {
    fs.iter().map(|f| f.to_vec()).collect()
}

fn tetrahedron() -> Solid {
    Solid {
        corners: 4,
        faces: faces(&[&[0, 1, 2], &[0, 2, 3], &[0, 3, 1], &[1, 2, 3]]),
        pgroup: vec![
            cyc(&[&[1, 2, 3], &[0]]),
            cyc(&[&[0, 1, 2], &[3]]),
            cyc(&[&[0, 3, 2], &[1]]),
            cyc(&[&[0, 3, 1], &[2]]),
            cyc(&[&[0, 1], &[2, 3]]),
            cyc(&[&[0, 2], &[1, 3]]),
            cyc(&[&[0, 3], &[1, 2]]),
        ],
    }
}

fn cube_faces() -> Vec<Vec<usize>> {
    faces(&[
        &[0, 1, 2, 3],
        &[0, 1, 5, 4],
        &[1, 2, 6, 5],
        &[2, 3, 7, 6],
        &[0, 3, 7, 4],
        &[4, 5, 6, 7],
    ])
}

fn cube() -> Solid {
    let pg: [[usize; 8]; 13] = [
        [1, 2, 3, 0, 5, 6, 7, 4],
        [4, 0, 3, 7, 5, 1, 2, 6],
        [4, 5, 1, 0, 7, 6, 2, 3],
        [1, 0, 4, 5, 2, 3, 7, 6],
        [6, 2, 1, 5, 7, 3, 0, 4],
        [6, 7, 3, 2, 5, 4, 0, 1],
        [3, 7, 4, 0, 2, 6, 5, 1],
        [4, 7, 6, 5, 0, 3, 2, 1],
        [6, 5, 4, 7, 2, 1, 0, 3],
        [0, 3, 7, 4, 1, 2, 6, 5],
        [5, 1, 0, 4, 6, 2, 3, 7],
        [5, 6, 2, 1, 4, 7, 3, 0],
        [7, 4, 0, 3, 6, 5, 1, 2],
    ];
    Solid {
        corners: 8,
        faces: cube_faces(),
        pgroup: pg.iter().map(|p| p.to_vec()).collect(),
    }
}

fn octahedron() -> Solid {
    Solid {
        corners: 6,
        faces: faces(&[
            &[0, 1, 2],
            &[0, 2, 3],
            &[0, 3, 4],
            &[0, 1, 4],
            &[1, 2, 5],
            &[2, 3, 5],
            &[3, 4, 5],
            &[1, 4, 5],
        ]),
        pgroup: pgroup_of_double(&cube_faces(), &cube().pgroup),
    }
}

fn dodecahedron_faces() -> Vec<Vec<usize>> {
    faces(&[
        &[0, 1, 2, 3, 4],
        &[0, 1, 6, 10, 5],
        &[1, 2, 7, 11, 6],
        &[2, 3, 8, 12, 7],
        &[3, 4, 9, 13, 8],
        &[0, 4, 9, 14, 5],
        &[5, 10, 16, 15, 14],
        &[6, 10, 16, 17, 11],
        &[7, 11, 17, 18, 12],
        &[8, 12, 18, 19, 13],
        &[9, 13, 19, 15, 14],
        &[15, 16, 17, 18, 19],
    ])
}

fn dodeca_pgroup() -> Vec<Af> {
    let f0: Af = vec![
        1, 2, 3, 4, 0, 6, 7, 8, 9, 5, 11, 12, 13, 14, 10, 16, 17, 18, 19, 15,
    ];
    let f1: Af = vec![
        5, 0, 4, 9, 14, 10, 1, 3, 13, 15, 6, 2, 8, 19, 16, 17, 11, 7, 12, 18,
    ];
    // "0104" is F0 then F1 then F0 four times, ...: a digit k > 1 repeats
    // the previous face turn k - 1 more times.
    let words = "0104 140 014 0410 010 1403 03104 04103 102 120 1304 01303 021302 03130 \
                 0412041 041204103 04120410 041204104 041204102 \
                 10 01 1402 0140 04102 0412 1204 1302 0130 03120";
    let mut out = vec![f0.clone(), f1.clone()];
    for w in words.split_whitespace() {
        let mut p: Af = perm::identity(20);
        let mut last: Option<&Af> = None;
        for ch in w.chars() {
            let (turn, count) = match ch {
                '0' => (&f0, 1),
                '1' => (&f1, 1),
                d => (last.unwrap(), d.to_digit(10).unwrap() as usize - 1),
            };
            last = Some(turn);
            for _ in 0..count {
                p = perm::mul(turn, &p);
            }
        }
        out.push(p);
    }
    out
}

fn dodecahedron() -> Solid {
    Solid {
        corners: 20,
        faces: dodecahedron_faces(),
        pgroup: dodeca_pgroup(),
    }
}

fn icosahedron() -> Solid {
    Solid {
        corners: 12,
        faces: faces(&[
            &[0, 1, 2],
            &[0, 2, 3],
            &[0, 3, 4],
            &[0, 4, 5],
            &[0, 1, 5],
            &[1, 6, 7],
            &[1, 2, 7],
            &[2, 7, 8],
            &[2, 3, 8],
            &[3, 8, 9],
            &[3, 4, 9],
            &[4, 9, 10],
            &[4, 5, 10],
            &[5, 6, 10],
            &[1, 5, 6],
            &[6, 7, 11],
            &[7, 8, 11],
            &[8, 9, 11],
            &[9, 10, 11],
            &[6, 10, 11],
        ]),
        pgroup: pgroup_of_double(&dodecahedron_faces(), &dodeca_pgroup()),
    }
}

/// The solid named `name` (`tetrahedron`, `cube`, `octahedron`,
/// `dodecahedron`, `icosahedron`), with its faces as `_pgroup_calcs`
/// lists them.
pub fn solid(name: &str) -> Option<Solid> {
    Some(match name {
        "tetrahedron" => tetrahedron(),
        "cube" => cube(),
        "octahedron" => octahedron(),
        "dodecahedron" => dodecahedron(),
        "icosahedron" => icosahedron(),
        _ => return None,
    })
}
