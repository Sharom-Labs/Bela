//! One Dormand–Prince 5(4) step with the FSAL property, its error estimate,
//! Hairer's dense-output coefficients and the stiffness indicator.
use bela_core::Result;

use crate::system::Rhs;

const C: [f64; 7] = [0.0, 1.0 / 5.0, 3.0 / 10.0, 4.0 / 5.0, 8.0 / 9.0, 1.0, 1.0];
const A: [[f64; 6]; 7] = [
    [0.0; 6],
    [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
    [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
    [
        19372.0 / 6561.0,
        -25360.0 / 2187.0,
        64448.0 / 6561.0,
        -212.0 / 729.0,
        0.0,
        0.0,
    ],
    [
        9017.0 / 3168.0,
        -355.0 / 33.0,
        46732.0 / 5247.0,
        49.0 / 176.0,
        -5103.0 / 18656.0,
        0.0,
    ],
    [
        35.0 / 384.0,
        0.0,
        500.0 / 1113.0,
        125.0 / 192.0,
        -2187.0 / 6784.0,
        11.0 / 84.0,
    ],
];
/// Fifth-order weights minus the embedded fourth-order ones.
const E: [f64; 7] = [
    71.0 / 57600.0,
    0.0,
    -71.0 / 16695.0,
    71.0 / 1920.0,
    -17253.0 / 339200.0,
    22.0 / 525.0,
    -1.0 / 40.0,
];
/// Hairer's dense-output weights (`dopri5`, `CONTD5`).
const D: [f64; 7] = [
    -12715105075.0 / 11282082432.0,
    0.0,
    87487479700.0 / 32700410799.0,
    -10690763975.0 / 1880347072.0,
    701980252875.0 / 199316789632.0,
    -1453857185.0 / 822651844.0,
    69997945.0 / 29380423.0,
];

pub(crate) struct Dopri {
    n: usize,
    /// Stage derivatives; `k[0]` is f at the step start (FSAL).
    pub k: [Vec<f64>; 7],
    stage: Vec<f64>,
    pub y1: Vec<f64>,
    pub error: Vec<f64>,
}

impl Dopri {
    pub fn new(n: usize) -> Self {
        Self {
            n,
            k: std::array::from_fn(|_| vec![0.0; n]),
            stage: vec![0.0; n],
            y1: vec![0.0; n],
            error: vec![0.0; n],
        }
    }

    /// Advance from `(t, y)` by `h`, given `k[0] = f(t, y)`. Returns the
    /// stiffness indicator `h ρ`, an estimate of `h |λ|` for the dominant
    /// eigenvalue (Hairer's test compares it with 3.25).
    pub fn step(&mut self, f: &dyn Rhs, t: f64, y: &[f64], h: f64) -> Result<f64> {
        let n = self.n;
        for s in 1..7 {
            for i in 0..n {
                let mut acc = 0.0;
                for (j, a) in A[s][..s].iter().enumerate() {
                    acc += a * self.k[j][i];
                }
                self.stage[i] = y[i] + h * acc;
            }
            if s == 6 {
                self.y1.copy_from_slice(&self.stage);
            }
            f.eval(t + C[s] * h, &self.stage, &mut self.k[s])?;
            if s == 5 {
                // Keep stage 6's input for the stiffness ratio.
                self.error.copy_from_slice(&self.stage);
            }
        }
        // ρ ≈ |f(y1) - f(y6)| / |y1 - y6|, with y6 saved in `error`.
        let (mut num, mut den) = (0.0, 0.0);
        for i in 0..n {
            num += (self.k[6][i] - self.k[5][i]).powi(2);
            den += (self.y1[i] - self.error[i]).powi(2);
        }
        let stiffness = if den > 0.0 {
            h * (num / den).sqrt()
        } else {
            0.0
        };
        for i in 0..n {
            let mut acc = 0.0;
            for (s, e) in E.iter().enumerate() {
                acc += e * self.k[s][i];
            }
            self.error[i] = h * acc;
        }
        Ok(stiffness)
    }

    /// The dense-output coefficients of the last step (`rcont1..5`).
    pub fn dense(&self, y: &[f64], h: f64) -> Box<[f64]> {
        let n = self.n;
        let mut out = vec![0.0; 5 * n];
        for i in 0..n {
            let diff = self.y1[i] - y[i];
            let bspl = h * self.k[0][i] - diff;
            out[i] = y[i];
            out[n + i] = diff;
            out[2 * n + i] = bspl;
            out[3 * n + i] = diff - h * self.k[6][i] - bspl;
            let mut acc = 0.0;
            for (s, d) in D.iter().enumerate() {
                acc += d * self.k[s][i];
            }
            out[4 * n + i] = h * acc;
        }
        out.into_boxed_slice()
    }
}
