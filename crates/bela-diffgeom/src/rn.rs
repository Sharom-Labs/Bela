//! The data of SymPy's `sympy.diffgeom.rn`: R^2 with its rectangular and
//! polar coordinate systems, R^3 with its rectangular, cylindrical and
//! spherical ones, the relations between them, and the names under which
//! their fields are attributes.

use crate::assume::Fact;
use crate::error::Result;
use crate::expr::{Context, Expr, Func};

/// A relation of `rn`: the names of the systems, the symbols of the first
/// and their images in the second.
pub type RnRelation = (&'static str, &'static str, Vec<Expr>, Vec<Expr>);

/// A field attribute of `rn`: its name, the index of the system, the kind
/// of field (`"scalar"`, `"vector"` or `"oneform"`) and the coordinate.
pub type RnField = (String, usize, &'static str, usize);

/// Complete immutable construction data for either frontend.
pub struct RnData {
    pub systems: Vec<(&'static str, Vec<Expr>)>,
    pub relations: Vec<RnRelation>,
    pub connections: Vec<(usize, usize, Vec<Expr>, Vec<Expr>)>,
    pub fields: Vec<RnField>,
}

/// Preserve the source's construction order: symbols, relations, dummy
/// connections, then field names. Frontends only wrap these collections.
pub fn data(c: &Context, dim: usize) -> Result<RnData> {
    let systems = rn_systems(c, dim)?;
    let syms = systems.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>();
    let relations = rn_relations(c, dim, &syms)?
        .into_iter()
        .map(|(a, b, x)| (systems[a].0, systems[b].0, syms[a].clone(), x))
        .collect();
    let dummies = rn_dummies(c, dim)?;
    let connections = rn_relations(c, dim, &dummies)?
        .into_iter()
        .map(|(a, b, x)| (a, b, dummies[a].clone(), x))
        .collect();
    Ok(RnData {
        systems,
        relations,
        connections,
        fields: rn_fields(dim),
    })
}

/// The names of the coordinate systems of R^`dim`, with the names of their
/// coordinates as `rn` exposes them and as their symbols are named.
fn systems(dim: usize) -> Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)> {
    if dim == 2 {
        vec![
            ("rectangular", vec!["x", "y"], vec!["x", "y"]),
            ("polar", vec!["r", "theta"], vec!["rho", "theta"]),
        ]
    } else {
        vec![
            ("rectangular", vec!["x", "y", "z"], vec!["x", "y", "z"]),
            (
                "cylindrical",
                vec!["rho", "psi", "z"],
                vec!["rho", "psi", "z"],
            ),
            (
                "spherical",
                vec!["r", "theta", "phi"],
                vec!["r", "theta", "phi"],
            ),
        ]
    }
}

/// The coordinate symbols of each system: real for the rectangular
/// coordinates, nonnegative for the others (the `z` of the cylindrical
/// system is the rectangular one).
pub fn rn_systems(c: &Context, dim: usize) -> Result<Vec<(&'static str, Vec<Expr>)>> {
    let real = [(Fact::Real, true)];
    let nonneg = [(Fact::Nonnegative, true)];
    systems(dim)
        .into_iter()
        .enumerate()
        .map(|(k, (name, _, syms))| {
            let syms = syms
                .iter()
                .map(|s| {
                    let given: &[(Fact, bool)] = if k == 0 || *s == "z" { &real } else { &nonneg };
                    c.symbol_with(s, given)
                })
                .collect::<Result<_>>()?;
            Ok((name, syms))
        })
        .collect()
}

/// The relations between the systems, in terms of `syms` (the symbols of
/// each system, as from [`rn_systems`], or dummies for the deprecated
/// `connect_to` ones), as indices of the systems.
pub fn rn_relations(
    c: &Context,
    dim: usize,
    syms: &[Vec<Expr>],
) -> Result<Vec<(usize, usize, Vec<Expr>)>> {
    let sq = |e: &Expr| c.pow(e, &c.integer(2));
    let hypot = |a: &Expr, b: &Expr| c.sqrt(&c.add([sq(a)?, sq(b)?])?);
    let atan2 = |y: &Expr, x: &Expr| c.func(Func::Atan2, &[y.clone(), x.clone()]);
    let cos = |e: &Expr| c.func(Func::Cos, std::slice::from_ref(e));
    let sin = |e: &Expr| c.func(Func::Sin, std::slice::from_ref(e));
    let mul = |a: Vec<Expr>| c.mul(a);
    if dim == 2 {
        let ([x, y], [r, t]) = (two(&syms[0]), two(&syms[1]));
        return Ok(vec![
            (0, 1, vec![hypot(&x, &y)?, atan2(&y, &x)?]),
            (
                1,
                0,
                vec![mul(vec![r.clone(), cos(&t)?])?, mul(vec![r, sin(&t)?])?],
            ),
        ]);
    }
    let ([x, y, z], [rho, psi, zc], [r, theta, phi]) =
        (three(&syms[0]), three(&syms[1]), three(&syms[2]));
    let r3 = c.sqrt(&c.add([sq(&x)?, sq(&y)?, sq(&z)?])?)?;
    let rc = hypot(&rho, &zc)?;
    Ok(vec![
        (0, 1, vec![hypot(&x, &y)?, atan2(&y, &x)?, z.clone()]),
        (
            1,
            0,
            vec![
                mul(vec![rho.clone(), cos(&psi)?])?,
                mul(vec![rho.clone(), sin(&psi)?])?,
                zc.clone(),
            ],
        ),
        (
            0,
            2,
            vec![
                r3.clone(),
                c.func(Func::Acos, &[c.div(&z, &r3)?])?,
                atan2(&y, &x)?,
            ],
        ),
        (
            2,
            0,
            vec![
                mul(vec![r.clone(), sin(&theta)?, cos(&phi)?])?,
                mul(vec![r.clone(), sin(&theta)?, sin(&phi)?])?,
                mul(vec![r.clone(), cos(&theta)?])?,
            ],
        ),
        (
            1,
            2,
            vec![
                rc.clone(),
                c.func(Func::Acos, &[c.div(&zc, &rc)?])?,
                psi.clone(),
            ],
        ),
        (
            2,
            1,
            vec![
                mul(vec![r.clone(), sin(&theta)?])?,
                phi.clone(),
                mul(vec![r, cos(&theta)?])?,
            ],
        ),
    ])
}

/// The dummies the deprecated `connect_to` relations are written in, as
/// `rn` names them, per system.
pub fn rn_dummies(c: &Context, dim: usize) -> Result<Vec<Vec<Expr>>> {
    let names: Vec<Vec<&str>> = if dim == 2 {
        vec![vec!["x", "y"], vec!["r", "theta"]]
    } else {
        vec![
            vec!["x", "y", "z"],
            vec!["rho", "psi", "z"],
            vec!["r", "theta", "phi"],
        ]
    };
    // One dummy per name: the `z` of the cylindrical system is that of
    // the rectangular one.
    let mut made: Vec<(&str, Expr)> = vec![];
    let mut out = vec![];
    for sys in names {
        let mut v = vec![];
        for n in sys {
            let d = match made.iter().find(|(m, _)| *m == n) {
                Some((_, d)) => d.clone(),
                None => {
                    let d = c.dummy(Some(n), &[], None)?;
                    made.push((n, d.clone()));
                    d
                }
            };
            v.push(d);
        }
        out.push(v);
    }
    Ok(out)
}

/// The fields `rn` makes attributes of its systems (and, for R^2, of the
/// manifold and the patch): the coordinate functions, the base vectors
/// `e_<name>` and the one-forms `d<name>` of each system.
pub fn rn_fields(dim: usize) -> Vec<RnField> {
    let mut out = vec![];
    for (kind, prefix) in [("scalar", ""), ("vector", "e_"), ("oneform", "d")] {
        for (k, (_, names, _)) in systems(dim).into_iter().enumerate() {
            for (i, n) in names.iter().enumerate() {
                out.push((format!("{prefix}{n}"), k, kind, i));
            }
        }
    }
    out
}

fn two(v: &[Expr]) -> [Expr; 2] {
    [v[0].clone(), v[1].clone()]
}

fn three(v: &[Expr]) -> [Expr; 3] {
    [v[0].clone(), v[1].clone(), v[2].clone()]
}
