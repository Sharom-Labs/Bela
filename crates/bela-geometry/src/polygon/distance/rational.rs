use crate::error::Result;
use crate::expr::{Context, Expr};
use crate::polygon::PolygonContext as _;
use num_bigint::Sign;
use num_rational::BigRational as Q;
use bela_core::interrupt;

struct Point(Q, Q);

impl Point {
    fn difference(&self, b: &Self) -> Self {
        Self(&self.0 - &b.0, &self.1 - &b.1)
    }

    fn dot(&self, b: &Self) -> Q {
        &self.0 * &b.0 + &self.1 * &b.1
    }

    fn cross(&self, b: &Self) -> Q {
        &self.0 * &b.1 - &self.1 * &b.0
    }
}

fn as_point(e: &Expr) -> Option<Point> {
    let [x, y] = e.args() else { return None };
    Some(Point(
        x.as_number()?.to_big_rational()?,
        y.as_number()?.to_big_rational()?,
    ))
}

struct Edge<'a> {
    start: &'a Point,
    end: &'a Point,
    direction: Point,
    length_squared: Q,
}

impl Edge<'_> {
    fn distance_squared(&self, p: &Point) -> Q {
        let q = p.difference(self.start);
        let along = q.dot(&self.direction);
        if along.numer().sign() != Sign::Plus {
            q.dot(&q)
        } else if along >= self.length_squared {
            let q = p.difference(self.end);
            q.dot(&q)
        } else {
            let cross = q.cross(&self.direction);
            &cross * &cross / &self.length_squared
        }
    }

    fn straddles(&self, b: &Self) -> bool {
        let s = self.direction.cross(&b.start.difference(self.start));
        let t = self.direction.cross(&b.end.difference(self.start));
        s.numer().sign() != t.numer().sign() || s.numer().sign() == Sign::NoSign
    }

    fn intersects(&self, b: &Self) -> bool {
        // The box check also handles disjoint collinear segments.
        let overlap = |p: &Q, q: &Q, r: &Q, s: &Q| p.min(q) <= r.max(s) && r.min(s) <= p.max(q);
        overlap(&self.start.0, &self.end.0, &b.start.0, &b.end.0)
            && overlap(&self.start.1, &self.end.1, &b.start.1, &b.end.1)
            && self.straddles(b)
            && b.straddles(self)
    }
}

fn edges(points: &[Point]) -> Vec<Edge<'_>> {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(start, end)| {
            let direction = end.difference(start);
            let length_squared = direction.dot(&direction);
            Edge {
                start,
                end,
                direction,
                length_squared,
            }
        })
        .collect()
}

pub(super) fn squared_distance(c: &Context, a: &Expr, b: &Expr) -> Result<Option<Q>> {
    let vertices =
        |p| -> Result<Option<Vec<_>>> { Ok(c.polygon_vertices(p)?.iter().map(as_point).collect()) };
    let (Some(a), Some(b)) = (vertices(a)?, vertices(b)?) else {
        return Ok(None);
    };
    let (a, b) = (edges(&a), edges(&b));
    let mut best = None;
    // For disjoint segments, a closest pair uses at least one endpoint:
    // either the edges are not parallel, or we can slide a minimizing pair
    // along the parallel edges without changing the distance. Each vertex
    // starts one edge, so the two projections below cover every such pair.
    // O(n*m) does not grow the asymptotic bound of the existing convexity
    // checks, which test O(n² + m²) pairs of sides.
    for e in &a {
        for (i, f) in b.iter().enumerate() {
            if i % 32 == 0 {
                interrupt::check()?;
            }
            if e.intersects(f) {
                // Intersecting boundaries are outside the compatibility
                // method's documented domain. Retain the existing warning
                // and fallback rather than changing those results here.
                return Ok(None);
            }
            let candidate = e.distance_squared(f.start).min(f.distance_squared(e.start));
            if best.as_ref().is_none_or(|x| &candidate < x) {
                best = Some(candidate);
            }
        }
    }
    Ok(best)
}
