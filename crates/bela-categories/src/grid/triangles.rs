//! The triangles of a diagram and their welding onto the grid: the first
//! part of the generic layout.
//!
//! The skeleton maps each edge (an unordered pair of objects) to the
//! morphisms between its ends; it also holds, without morphisms, the edges
//! that close a triangle with two others. The layout places the "simplest"
//! triangle first and welds the others, one by one, to the fringe (the
//! edges on the outside of what is placed).

use super::{ObjGrid, Pt};
use crate::keys::list_key;
use crate::order::{Key, compare, sort_key};
use crate::{Cat, OrdMap};
use crate::{Error, Expr, Result};

/// An unordered pair of distinct objects.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Edge(Expr, Expr);

impl Edge {
    pub fn new(a: Expr, b: Expr) -> Edge {
        if compare(&a, &b).is_gt() {
            Edge(b, a)
        } else {
            Edge(a, b)
        }
    }

    pub fn contains(&self, x: &Expr) -> bool {
        self.0 == *x || self.1 == *x
    }

    pub fn ends(&self) -> [&Expr; 2] {
        [&self.0, &self.1]
    }

    /// The end that isn't `x`.
    pub fn other(&self, x: &Expr) -> &Expr {
        if self.0 == *x { &self.1 } else { &self.0 }
    }

    /// The edge closing a triangle with `self` and `e`, when they share
    /// exactly one end.
    pub fn juxtapose(&self, e: &Edge) -> Option<Edge> {
        let common: Vec<&Expr> = self.ends().into_iter().filter(|x| e.contains(x)).collect();
        match common[..] {
            [c] => Some(Edge::new(self.other(c).clone(), e.other(c).clone())),
            _ => None,
        }
    }

    /// The ends in SymPy's order.
    pub fn sorted(&self) -> [Expr; 2] {
        let [a, b] = self.ends();
        if sort_key(a) > sort_key(b) {
            [b.clone(), a.clone()]
        } else {
            [a.clone(), b.clone()]
        }
    }
}

/// Edges with the morphisms between their ends, in insertion order.
pub type Skeleton = OrdMap<Edge, Vec<Expr>>;

/// Three edges forming a triangle.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Triangle([Edge; 3]);

impl Triangle {
    fn new(a: Edge, b: Edge, c: Edge) -> Triangle {
        let mut e = [a, b, c];
        e.sort_by(|x, y| compare(&x.0, &y.0).then_with(|| compare(&x.1, &y.1)));
        Triangle(e)
    }

    pub fn edges(&self) -> &[Edge; 3] {
        &self.0
    }

    pub fn contains(&self, e: &Edge) -> bool {
        self.0.contains(e)
    }

    /// The three objects.
    pub fn objects(&self) -> Vec<Expr> {
        let mut v: Vec<Expr> = vec![];
        for e in &self.0 {
            for x in e.ends() {
                if !v.contains(x) {
                    v.push(x.clone());
                }
            }
        }
        v
    }

    /// The vertex opposite the edge between `a` and `b`.
    pub fn other_vertex(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.objects()
            .into_iter()
            .find(|x| x != a && x != b)
            .ok_or_else(|| Error::InvalidArgument("degenerate triangle".into()))
    }
}

/// Whether the cell holds an object (Python's truth of it).
pub(crate) fn occupied(cell: &Option<Expr>) -> bool {
    cell.as_ref().is_some_and(crate::truthy)
}

impl Cat<'_> {
    /// The edges of the morphisms, and those closing triangles.
    pub(super) fn skeleton(&self, morphisms: &[Expr]) -> Result<Skeleton> {
        let mut edges = Skeleton::new();
        for m in morphisms {
            let e = Edge::new(self.domain(m)?, self.codomain(m)?);
            match edges.get_mut(&e) {
                Some(v) => v.push(m.clone()),
                None => edges.insert(e, vec![m.clone()]),
            }
        }
        let first: Vec<Edge> = edges.keys().cloned().collect();
        for w in &first {
            for v in &first {
                if let Some(wv) = w.juxtapose(v) {
                    if !edges.contains_key(&wv) {
                        edges.insert(wv, vec![]);
                    }
                }
            }
        }
        Ok(edges)
    }

    /// The triangles with morphisms on at least two sides, simplest first
    /// (by the lengths of the morphisms on the sides, then the objects).
    pub(super) fn triangles(&self, skeleton: &Skeleton) -> Vec<Triangle> {
        let mut tris: Vec<Triangle> = vec![];
        for w in skeleton.keys() {
            for v in skeleton.keys() {
                if let Some(wv) = w.juxtapose(v) {
                    if skeleton.contains_key(&wv) {
                        let t = Triangle::new(w.clone(), v.clone(), wv);
                        if !tris.contains(&t) {
                            tris.push(t);
                        }
                    }
                }
            }
        }
        let meaningful = |e: &Edge| skeleton.get(e).is_some_and(|m| !m.is_empty());
        tris.retain(|t| t.edges().iter().filter(|e| meaningful(e)).count() >= 2);
        let mut keyed: Vec<(Key, Triangle)> = tris
            .into_iter()
            .map(|t| (self.triangle_key(&t, skeleton), t))
            .collect();
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        keyed.into_iter().map(|(_, t)| t).collect()
    }

    fn triangle_key(&self, t: &Triangle, skeleton: &Skeleton) -> Key {
        let size: usize = t
            .edges()
            .iter()
            .filter_map(|e| skeleton.get(e))
            .filter_map(|ms| ms.iter().map(|m| self.length(m)).max())
            .sum();
        let objects = crate::keys::sorted(t.objects());
        Key::Tuple(vec![Key::Int(size as i64), list_key(&objects)].into())
    }
}

/// The first edge to place of a triangle: of its sides with morphisms, the
/// first in SymPy's order, its ends ordered.
pub(super) fn root_edge(t: &Triangle, skeleton: &Skeleton) -> [Expr; 2] {
    let mut candidates: Vec<[Expr; 2]> = t
        .edges()
        .iter()
        .filter(|e| skeleton.get(e).is_some_and(|m| !m.is_empty()))
        .map(Edge::sorted)
        .collect();
    candidates.sort_by_cached_key(|c| list_key(c));
    candidates.swap_remove(0)
}

/// Whether `pt` is outside the grid or an empty cell.
pub(super) fn empty_point(pt: Pt, grid: &ObjGrid) -> bool {
    let (i, j) = pt;
    if i < 0 || j < 0 || i >= grid.height() as i64 || j >= grid.width() as i64 {
        return true;
    }
    grid.get(i, j).is_ok_and(Option::is_none)
}

/// Place `obj` at `pt`, which may be one past an edge of the grid: the grid
/// grows, and the fringe moves with a prepended row or column. The offset
/// of the old cells.
pub(super) fn put_object(
    pt: Pt,
    obj: Expr,
    grid: &mut ObjGrid,
    fringe: &mut [(Pt, Pt)],
) -> Result<Pt> {
    let (mut i, mut j) = pt;
    let mut offset = (0, 0);
    if i == -1 {
        grid.prepend_row();
        i = 0;
        offset = (1, 0);
        for (a, b) in fringe.iter_mut() {
            a.0 += 1;
            b.0 += 1;
        }
    } else if i == grid.height() as i64 {
        grid.append_row();
    }
    if j == -1 {
        j = 0;
        offset.1 = 1;
        grid.prepend_column();
        for (a, b) in fringe.iter_mut() {
            a.1 += 1;
            b.1 += 1;
        }
    } else if j == grid.width() as i64 {
        grid.append_column();
    }
    grid.set(i, j, Some(obj))?;
    Ok(offset)
}

/// Of two cells, the one to place the vertex `obj` in, welding to the edge
/// `(a, b)`: an empty one, and of two empty ones that which draws a side
/// with morphisms perpendicular to the edge.
fn choose_target(
    pt1: Pt,
    pt2: Pt,
    a: Pt,
    obj: &Expr,
    skeleton: &Skeleton,
    grid: &ObjGrid,
) -> Result<Option<Pt>> {
    let (e1, e2) = (empty_point(pt1, grid), empty_point(pt2, grid));
    if e1 && e2 {
        let side = match grid.get(a.0, a.1)? {
            Some(x) if x != obj => skeleton.get(&Edge::new(x.clone(), obj.clone())),
            _ => None,
        };
        return Ok(Some(if side.is_some_and(|m| !m.is_empty()) {
            pt1
        } else {
            pt2
        }));
    }
    Ok(if e1 {
        Some(pt1)
    } else if e2 {
        Some(pt2)
    } else {
        None
    })
}

/// A triangle and an edge of the fringe it can be welded to.
pub(super) fn find_weld(
    triangles: &[Triangle],
    fringe: &[(Pt, Pt)],
    grid: &ObjGrid,
) -> Result<Option<(Triangle, (Pt, Pt))>> {
    for t in triangles {
        for &(a, b) in fringe {
            if let (Some(x), Some(y)) = (grid.get(a.0, a.1)?, grid.get(b.0, b.1)?) {
                if x != y && t.contains(&Edge::new(x.clone(), y.clone())) {
                    return Ok(Some((t.clone(), (a, b))));
                }
            }
        }
    }
    Ok(None)
}

/// Weld `t` to the fringe edge `(a, b)`. True when the edge turned out not
/// to be on the fringe: it is dropped, and the search restarts.
pub(super) fn weld(
    t: &Triangle,
    (a, b): (Pt, Pt),
    fringe: &mut Vec<(Pt, Pt)>,
    grid: &mut ObjGrid,
    skeleton: &Skeleton,
) -> Result<bool> {
    let cell = |g: &ObjGrid, p: Pt| -> Result<Expr> {
        g.get(p.0, p.1)?
            .clone()
            .ok_or_else(|| Error::InvalidArgument("empty fringe cell".into()))
    };
    let obj = t.other_vertex(&cell(grid, a)?, &cell(grid, b)?)?;
    let drop_edge = |fringe: &mut Vec<(Pt, Pt)>| {
        if let Some(k) = fringe.iter().position(|e| *e == (a, b)) {
            fringe.remove(k);
        }
    };
    let target = if (a.0 - b.0).abs() == 1 && (a.1 - b.1).abs() == 1 {
        // A diagonal edge: one of the other two corners.
        let mut target = (a.0, b.1);
        if occupied(grid.get(target.0, target.1)?) {
            target = (b.0, a.1);
            if occupied(grid.get(target.0, target.1)?) {
                drop_edge(fringe);
                return Ok(true);
            }
        }
        Some(target)
    } else if a.0 == b.0 {
        // Horizontal: below, else above.
        let below = choose_target((a.0 + 1, a.1), (a.0 + 1, b.1), a, &obj, skeleton, grid)?;
        match below {
            Some(p) => Some(p),
            None => match choose_target((a.0 - 1, a.1), (a.0 - 1, b.1), a, &obj, skeleton, grid)? {
                Some(p) => Some(p),
                None => {
                    drop_edge(fringe);
                    return Ok(true);
                }
            },
        }
    } else if a.1 == b.1 {
        // Vertical: to the right, else to the left.
        let right = choose_target((a.0, a.1 + 1), (b.0, a.1 + 1), a, &obj, skeleton, grid)?;
        match right {
            Some(p) => Some(p),
            None => match choose_target((a.0, a.1 - 1), (b.0, a.1 - 1), a, &obj, skeleton, grid)? {
                Some(p) => Some(p),
                None => {
                    drop_edge(fringe);
                    return Ok(true);
                }
            },
        }
    } else {
        None
    };
    let target =
        target.ok_or_else(|| Error::Type("cannot unpack non-iterable NoneType object".into()))?;
    let off = put_object(target, obj, grid, fringe)?;
    let shift = |p: Pt| (p.0 + off.0, p.1 + off.1);
    let (target, a, b) = (shift(target), shift(a), shift(b));
    fringe.push((a, target));
    fringe.push((b, target));
    Ok(false)
}
