//! The layouts: generic (triangles welded together), sequential (a
//! depth-first walk, as close to a line as possible), by groups, and the
//! split into connected components.

use std::collections::HashMap;

use super::triangles::{Triangle, empty_point, find_weld, occupied, put_object, root_edge, weld};
use super::{DiagramGrid, Groups, Hints, ObjGrid, Pt, Skeleton};
use crate::hash::ExprSet;
use crate::keys::sorted;
use crate::order::sort_key;
use crate::{Cat, Diagram, Morphisms, OrdMap};
use crate::{Error, Expr, Result};

impl Cat<'_> {
    /// The objects of a diagram, in the order of its set.
    pub(super) fn objects(&self, d: &Diagram) -> Result<Vec<Expr>> {
        self.ctx.set_elements(&d.objects)
    }

    /// The generic layout of a connected diagram.
    pub(super) fn generic_layout(&self, d: &Diagram, morphisms: &[Expr]) -> Result<ObjGrid> {
        let all: Vec<Expr> = self.objects(d)?;
        let all_set: ExprSet = all.iter().cloned().collect();
        if all.len() == 1 {
            let mut grid = ObjGrid::new(1, 1);
            grid.set(0, 0, Some(all[0].clone()))?;
            return Ok(grid);
        }
        let skeleton = self.skeleton(morphisms)?;
        let mut grid = ObjGrid::new(2, 1);
        if skeleton.len() == 1 {
            // A single morphism, drawn horizontally.
            let objects = sorted(all);
            grid.set(0, 0, Some(objects[0].clone()))?;
            grid.set(0, 1, Some(objects[1].clone()))?;
            return Ok(grid);
        }
        let mut triangles = self.triangles(&skeleton);
        let first = triangles
            .first()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let [r0, r1] = root_edge(first, &skeleton);
        grid.set(0, 0, Some(r0.clone()))?;
        grid.set(0, 1, Some(r1.clone()))?;
        let mut fringe: Vec<(Pt, Pt)> = vec![((0, 0), (0, 1))];
        let mut placed: ExprSet = [r0, r1].into_iter().collect();
        while placed != all_set {
            if let Some((t, edge)) = find_weld(&triangles, &fringe, &grid)? {
                if weld(&t, edge, &mut fringe, &mut grid, &skeleton)? {
                    continue;
                }
                placed.extend(t.objects());
            } else {
                // Attach a triangle by a vertex, or else lay out what is left
                // on its own and put it to the right.
                match pseudopod(&triangles, &mut fringe, &mut grid, &skeleton, &placed)? {
                    Some(obj) if crate::truthy(&obj) => {
                        placed.insert(obj);
                    }
                    _ => {
                        let rest: Vec<Expr> = all
                            .iter()
                            .filter(|x| !placed.contains(*x))
                            .cloned()
                            .collect();
                        let rest = self.ctx.finite_set(rest, true)?;
                        let sub = self.subdiagram_from_objects(d, &rest)?;
                        let rest = DiagramGrid::new(self, &sub, None, &Hints::default())?.grid;
                        return glue_right(&grid, &rest);
                    }
                }
            }
            triangles.retain(|t| !t.objects().iter().all(|x| placed.contains(x)));
        }
        Ok(grid)
    }

    /// The neighbours of each object (both ways along the morphisms), in
    /// SymPy's order.
    fn undirected_graph(
        &self,
        objects: &[Expr],
        morphisms: &[Expr],
    ) -> Result<OrdMap<Expr, Vec<Expr>>> {
        let mut adj: OrdMap<Expr, Vec<Expr>> =
            objects.iter().map(|o| (o.clone(), vec![])).collect();
        let missing = |o: &Expr| Error::Key(format!("{o}"));
        for m in morphisms {
            let (dom, cod) = (self.domain(m)?, self.codomain(m)?);
            adj.get_mut(&dom)
                .ok_or_else(|| missing(&dom))?
                .push(cod.clone());
            adj.get_mut(&cod).ok_or_else(|| missing(&cod))?.push(dom);
        }
        for v in adj.values_mut() {
            v.sort_by_cached_key(sort_key);
        }
        Ok(adj)
    }

    /// The sequential layout: a depth-first walk from an object with the
    /// fewest neighbours, each object to the right of the one it is reached
    /// from, siblings below one another.
    pub(super) fn sequential_layout(&self, d: &Diagram, morphisms: &[Expr]) -> Result<ObjGrid> {
        let objects = self.objects(d)?;
        let adj = self.undirected_graph(&objects, morphisms)?;
        let degree = |x: &Expr| adj.get(x).map_or(0, Vec::len);
        let candidates = sorted(objects.iter().cloned());
        let root = candidates
            .iter()
            .min_by_key(|x| degree(x))
            .ok_or_else(|| Error::InvalidArgument("min() arg is an empty sequence".into()))?
            .clone();
        let mut grid = ObjGrid::new(1, 1);
        grid.set(0, 0, Some(root.clone()))?;
        let mut placed: ExprSet = [root].into_iter().collect();
        fn place(
            adj: &OrdMap<Expr, Vec<Expr>>,
            pt: Pt,
            grid: &mut ObjGrid,
            placed: &mut ExprSet,
        ) -> Result<()> {
            let mut next = (pt.0, pt.1 + 1);
            let here = grid.get(pt.0, pt.1)?.clone();
            let neighbours = here
                .as_ref()
                .and_then(|h| adj.get(h))
                .cloned()
                .unwrap_or_default();
            for n in neighbours {
                if placed.contains(&n) {
                    continue;
                }
                put_object(next, n.clone(), grid, &mut [])?;
                placed.insert(n);
                place(adj, next, grid, placed)?;
                next = (next.0 + 1, next.1);
            }
            Ok(())
        }
        place(&adj, (0, 0), &mut grid, &mut placed)?;
        Ok(grid)
    }

    /// The diagrams of the connected components (an isolated object gets
    /// its identity, so that it isn't lost).
    pub(super) fn connected_components(
        &self,
        d: &Diagram,
        morphisms: &OrdMap<Expr, Expr>,
    ) -> Result<Vec<Diagram>> {
        let objects = self.objects(d)?;
        let keys: Vec<Expr> = morphisms.keys().cloned().collect();
        let adj = self.undirected_graph(&objects, &keys)?;
        let mut index: OrdMap<Expr, Option<usize>> =
            objects.iter().map(|o| (o.clone(), None)).collect();
        fn visit(
            o: &Expr,
            k: usize,
            adj: &OrdMap<Expr, Vec<Expr>>,
            index: &mut OrdMap<Expr, Option<usize>>,
        ) {
            index.insert(o.clone(), Some(k));
            for n in adj.get(o).cloned().unwrap_or_default() {
                if index.get(&n).is_some_and(Option::is_none) {
                    visit(&n, k, adj, index);
                }
            }
        }
        let mut count = 0;
        for o in &objects {
            if index.get(o).is_some_and(Option::is_none) {
                visit(o, count, &adj, &mut index);
                count += 1;
            }
        }
        let mut parts: Vec<Vec<Expr>> = vec![vec![]; count];
        for (o, k) in index.iter() {
            parts[k.unwrap_or(0)].push(o.clone());
        }
        let mut out = vec![];
        for part in parts {
            let mut items = vec![];
            for (m, props) in morphisms.iter() {
                if part.contains(&self.domain(m)?) && part.contains(&self.codomain(m)?) {
                    items.push((m.clone(), props.clone()));
                }
            }
            if part.len() == 1 {
                items.push((self.identity(None, &part[0])?, self.ctx.empty_set()));
            }
            let items: OrdMap<Expr, Expr> = items.into_iter().collect();
            out.push(self.diagram(Some(&Morphisms::Dict(items.into_items())), None)?);
        }
        Ok(out)
    }

    /// The layout by groups: each group laid out on its own, then the
    /// groups laid out as objects, the morphisms between them as dummies.
    pub(super) fn group_layout(
        &self,
        d: &Diagram,
        groups: &Groups,
        morphisms: &[Expr],
        hints: &Hints,
    ) -> Result<ObjGrid> {
        let mut obj_groups: HashMap<Expr, Expr> = HashMap::new();
        let mut grids: OrdMap<Expr, ObjGrid> = OrdMap::new();
        for (group, local) in &groups.items {
            match group {
                super::Group::Set(set) => {
                    for o in self.ctx.set_elements(set)? {
                        obj_groups.insert(o, set.clone());
                    }
                    let sub = self.subdiagram_from_objects(d, set)?;
                    let hints = local.as_ref().unwrap_or(hints);
                    grids.insert(set.clone(), DiagramGrid::new(self, &sub, None, hints)?.grid);
                }
                super::Group::Object(o) => {
                    obj_groups.insert(o.clone(), o.clone());
                }
            }
        }
        let group_of = |o: &Expr| {
            obj_groups
                .get(o)
                .cloned()
                .ok_or_else(|| Error::Key(format!("{o}")))
        };
        let mut dummies = vec![];
        for m in morphisms {
            let (dom, cod) = (group_of(&self.domain(m)?)?, group_of(&self.codomain(m)?)?);
            if dom != cod {
                dummies.push(self.named_str(&dom, &cod, "dummy")?);
            }
        }
        let top = self.diagram(Some(&Morphisms::List(dummies)), None)?;
        let top = DiagramGrid::new(self, &top, None, &Hints::default())?.grid;
        let size = |cell: &Option<Expr>| match cell.as_ref().and_then(|c| grids.get(c)) {
            Some(g) => (g.height(), g.width()),
            None => (1, 1),
        };
        let heights: Vec<usize> = top
            .rows()
            .iter()
            .map(|row| row.iter().map(|c| size(c).0).max().unwrap_or(0))
            .collect();
        let widths: Vec<usize> = (0..top.width())
            .map(|j| {
                top.rows()
                    .iter()
                    .map(|row| size(&row[j]).1)
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let mut grid = ObjGrid::new(widths.iter().sum(), heights.iter().sum());
        let mut row0 = 0;
        for (i, row) in top.rows().iter().enumerate() {
            let mut col0 = 0;
            for (j, cell) in row.iter().enumerate() {
                match cell.as_ref().and_then(|c| grids.get(c)) {
                    Some(local) => {
                        for ((li, lj), c) in local.cells() {
                            grid.set(row0 + li, col0 + lj, c.clone())?;
                        }
                    }
                    None => grid.set(row0, col0, cell.clone())?,
                }
                col0 += widths[j] as i64;
            }
            row0 += heights[i] as i64;
        }
        Ok(grid)
    }
}

/// Attach a triangle to the structure by a vertex: from the first placed
/// object (row by row) that has a triangle sharing only it with what is
/// placed, grow an edge with morphisms of that triangle into a free
/// neighbouring cell. The object placed.
fn pseudopod(
    triangles: &[Triangle],
    fringe: &mut Vec<(Pt, Pt)>,
    grid: &mut ObjGrid,
    skeleton: &Skeleton,
    placed: &ExprSet,
) -> Result<Option<Expr>> {
    for i in 0..grid.height() as i64 {
        for j in 0..grid.width() as i64 {
            let cell = grid.get(i, j)?.clone();
            if !occupied(&cell) {
                continue;
            }
            let obj = cell.unwrap();
            let good = |t: &&Triangle| {
                let objs = t.objects();
                objs.contains(&obj) && objs.iter().all(|x| *x == obj || !placed.contains(x))
            };
            let Some(t) = triangles.iter().find(good) else {
                continue;
            };
            let mut candidates: Vec<_> = t
                .edges()
                .iter()
                .filter(|e| skeleton.get(e).is_some_and(|m| !m.is_empty()))
                .collect();
            let ctx = obj.context();
            let mut keyed = vec![];
            for e in candidates.drain(..) {
                let [a, b] = e.ends();
                keyed.push((
                    sort_key(&ctx.finite_set(vec![a.clone(), b.clone()], true)?),
                    e,
                ));
            }
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            let Some((_, edge)) = keyed.into_iter().find(|(_, e)| e.contains(&obj)) else {
                return Err(Error::Index("list index out of range".into()));
            };
            let other = edge.other(&obj).clone();
            let neighbours = [
                (i - 1, j),
                (i, j + 1),
                (i + 1, j),
                (i, j - 1),
                (i - 1, j - 1),
                (i - 1, j + 1),
                (i + 1, j - 1),
                (i + 1, j + 1),
            ];
            for pt in neighbours {
                if empty_point(pt, grid) {
                    let off = put_object(pt, other.clone(), grid, fringe)?;
                    let here = (i + off.0, j + off.1);
                    fringe.push((here, (pt.0 + off.0, pt.1 + off.1)));
                    return Ok(Some(other));
                }
            }
        }
    }
    Ok(None)
}

/// `grid` with `rest` to its right, copied as SymPy does (the cells of
/// `grid` with their row and column swapped).
fn glue_right(grid: &ObjGrid, rest: &ObjGrid) -> Result<ObjGrid> {
    let mut out = ObjGrid::new(
        grid.width() + rest.width(),
        grid.height().max(rest.height()),
    );
    for i in 0..grid.width() as i64 {
        for j in 0..grid.height() as i64 {
            out.set(i, j, grid.get(i, j)?.clone())?;
        }
    }
    let start = grid.width() as i64;
    for ((i, j), c) in rest.cells() {
        out.set(i, start + j, c.clone())?;
    }
    Ok(out)
}
