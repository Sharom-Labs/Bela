//! `eval_rational`'s bisection of a complex root's rectangle, guided by a
//! certified approximation of the root.
//!
//! Each `_inner_refine` bisects the longer side (vertically when wider
//! than high) and keeps the half that contains the root. Where the
//! certified disk around the root lies on one side of the bisecting line,
//! that half is known without counting roots on its boundary; only the
//! final rectangle (or the one where the disk meets a line) is analysed.
//! The rectangles are therefore exactly SymPy's.

use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::Signed;
use bela_polys_roots::ComplexInterval;

/// One axis has endpoints `lo/denom` and `(lo+span)/denom`. Bisecting
/// doubles the denominator without changing the span. No rational reduction
/// is needed between bisections, even for nondyadic initial endpoints.
struct Axis {
    lo: BigInt,
    span: BigInt,
    denom: BigInt,
}

impl Axis {
    fn new(lo: &Q, hi: &Q) -> Self {
        let left = lo.numer() * hi.denom();
        let right = hi.numer() * lo.denom();
        Self {
            span: right - &left,
            lo: left,
            denom: lo.denom() * hi.denom(),
        }
    }

    fn ends(&self) -> (Q, Q) {
        (
            Q::new(self.lo.clone(), self.denom.clone()),
            Q::new(&self.lo + &self.span, self.denom.clone()),
        )
    }

    fn midpoint(&self) -> Q {
        Q::new((&self.lo << 1usize) + &self.span, &self.denom << 1usize)
    }

    fn fits(&self, tolerance: &Q) -> bool {
        &self.span * tolerance.denom() < tolerance.numer() * &self.denom
    }

    fn wider_than(&self, other: &Self) -> bool {
        &self.span * &other.denom > &other.span * &self.denom
    }

    /// Keep the half containing the disk, or leave the axis unchanged when
    /// the disk touches the cut and exact root counting is needed.
    fn bisect(&mut self, (low, high): &(Q, Q)) -> bool {
        let mid = (&self.lo << 1usize) + &self.span;
        let denom = &self.denom << 1usize;
        if high.numer() * &denom < &mid * high.denom() {
            self.lo <<= 1usize;
        } else if low.numer() * &denom > &mid * low.denom() {
            self.lo = mid;
        } else {
            return false;
        }
        self.denom = denom;
        true
    }
}

/// The short-lived rectangle in the upper root's coordinates, or a
/// materialized interval. Boxing the axes would allocate on each step.
#[allow(clippy::large_enum_variant)]
enum State {
    Geometric(Axis, Axis),
    Exact(ComplexInterval),
}

/// The interval `eval_rational(n=...)` leaves for a complex, not purely
/// imaginary root of `rect` with relative tolerance `rtol`, given its
/// approximation `root` within `radius` (a disk inside `rect`). `None`
/// when the rectangles can't be analysed.
pub(super) fn refine_to_tolerance(
    rect: &ComplexInterval,
    root: &(Q, Q),
    radius: &Q,
    rtol: &Q,
) -> Option<ComplexInterval> {
    let conj = rect.conj();
    let (re, im) = (&root.0, if conj { -&root.1 } else { root.1.clone() });
    let x_disk = (re - radius, re + radius);
    let y_disk = (&im - radius, &im + radius);
    let actual = |x: &Axis, y: &Axis| {
        let (u, s) = x.ends();
        let (v, t) = y.ends();
        if conj {
            ((u, -t), (s, -v))
        } else {
            ((u, v), (s, t))
        }
    };
    let fits = |st: &State, (tx, ty): &(Q, Q)| match st {
        State::Geometric(x, y) => x.fits(tx) && y.fits(ty),
        State::Exact(z) => z.dx() < *tx && z.dy() < *ty,
    };
    let tolerance = |st: &State| {
        let (cx, cy) = match st {
            // A conjugate flip cannot change the absolute tolerances.
            State::Geometric(x, y) => (x.midpoint(), y.midpoint()),
            State::Exact(z) => z.center(),
        };
        ((cx * rtol).abs(), (cy * rtol).abs())
    };
    let step = |st: State| -> Option<State> {
        match st {
            State::Geometric(mut x, mut y) => {
                let decided = if x.wider_than(&y) {
                    x.bisect(&x_disk)
                } else {
                    y.bisect(&y_disk)
                };
                if decided {
                    Some(State::Geometric(x, y))
                } else {
                    let (aa, bb) = actual(&x, &y);
                    Some(State::Exact(
                        rect.refine_box(&aa, &bb).ok()?.inner_refine().ok()?,
                    ))
                }
            }
            State::Exact(z) => Some(State::Exact(z.inner_refine().ok()?)),
        }
    };
    let (a, b) = (rect.a(), rect.b());
    let mut st = State::Geometric(Axis::new(&a.0, &b.0), Axis::new(&a.1, &b.1));
    let mut target = tolerance(&st);
    loop {
        // refine_size keeps the tolerance fixed until the rectangle fits.
        // Only then recompute the tolerance from the new center.
        if fits(&st, &target) {
            target = tolerance(&st);
            if fits(&st, &target) {
                break;
            }
        }
        st = step(st)?;
    }
    match st {
        State::Exact(z) => Some(z),
        State::Geometric(x, y) => {
            let (aa, bb) = actual(&x, &y);
            if aa == (rect.ax(), rect.ay()) && bb == (rect.bx(), rect.by()) {
                return Some(rect.clone());
            }
            // Every kept half holds the disk strictly inside, so the box
            // isolates the root: its boundary analysis can wait until a
            // bisection needs it (an evaluation at this precision never does).
            rect.shrink_certified(&aa, &bb).ok()
        }
    }
}
