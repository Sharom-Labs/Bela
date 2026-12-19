//! Dense output: one interpolant per accepted step.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Hairer's fourth-order continuous extension of Dormand–Prince 5(4):
    /// five coefficient vectors.
    Dopri,
    /// The second-order interpolant of Rosenbrock 2(3): `y0`, `h k1`, `h k2`.
    Rosenbrock,
}

#[derive(Clone, Debug)]
pub(crate) struct Segment {
    pub t: f64,
    pub h: f64,
    pub kind: Kind,
    pub coefficients: Box<[f64]>,
}

impl Segment {
    /// The interpolated state at `t` (within or at the ends of the step).
    pub fn value(&self, t: f64, out: &mut [f64]) {
        let n = out.len();
        let theta = ((t - self.t) / self.h).clamp(0.0, 1.0);
        let c = |k: usize| &self.coefficients[k * n..(k + 1) * n];
        match self.kind {
            Kind::Dopri => {
                let theta1 = 1.0 - theta;
                let c = [c(0), c(1), c(2), c(3), c(4)];
                for (i, o) in out.iter_mut().enumerate() {
                    *o = c[0][i]
                        + theta
                            * (c[1][i]
                                + theta1 * (c[2][i] + theta * (c[3][i] + theta1 * c[4][i])));
                }
            }
            Kind::Rosenbrock => {
                let d = crate::rosenbrock::D;
                let w1 = theta * (1.0 - theta) / (1.0 - 2.0 * d);
                let w2 = theta * (theta - 2.0 * d) / (1.0 - 2.0 * d);
                let c = [c(0), c(1), c(2)];
                for (i, o) in out.iter_mut().enumerate() {
                    *o = c[0][i] + w1 * c[1][i] + w2 * c[2][i];
                }
            }
        }
    }

    /// Component `i` of the interpolated state at the fractions `theta` (in
    /// `[0, 1]`) of the step.
    pub fn sample(&self, i: usize, theta: &[f64], out: &mut [f64]) {
        let points = out.iter_mut().zip(theta);
        match self.kind {
            Kind::Dopri => {
                let c: [f64; 5] = self.component(i);
                for (o, theta) in points {
                    let theta1 = 1.0 - theta;
                    *o = c[0] + theta * (c[1] + theta1 * (c[2] + theta * (c[3] + theta1 * c[4])));
                }
            }
            Kind::Rosenbrock => {
                let d = crate::rosenbrock::D;
                let c: [f64; 3] = self.component(i);
                let (c1, c2) = (c[1] / (1.0 - 2.0 * d), c[2] / (1.0 - 2.0 * d));
                for (o, theta) in points {
                    *o = c[0] + theta * ((1.0 - theta) * c1 + (theta - 2.0 * d) * c2);
                }
            }
        }
    }

    /// How much component `i` changes over the step.
    pub fn change(&self, i: usize) -> f64 {
        match self.kind {
            Kind::Dopri => self.component::<5>(i)[1],
            Kind::Rosenbrock => self.component::<3>(i)[2],
        }
    }

    fn component<const K: usize>(&self, i: usize) -> [f64; K] {
        let n = self.coefficients.len() / K;
        std::array::from_fn(|k| self.coefficients[k * n + i])
    }
}
