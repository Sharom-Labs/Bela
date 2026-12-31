//! Values of expressions at points, integrals included.

use bela_core::{Context, Expr, Result};
use bela_eval::{Complex64, Program};
use bela_ode::ode::util::*;

/// Expressions compiled for given inputs.
pub struct Values {
    program: Program,
    /// The integrals in the expressions; their values are further inputs.
    integrals: Vec<Quadrature>,
}

struct Quadrature {
    /// The integrand with the variable of integration as the last input.
    body: Values,
    limits: Values,
}

/// Nodes on (0, 1) and weights of Gauss's rule with ten points.
const RULE: [(f64, f64); 10] = [
    (0.013_046_735_741_414_1, 0.033_335_672_154_344_1),
    (0.067_468_316_655_507_7, 0.074_725_674_575_290_3),
    (0.160_295_215_850_487_8, 0.109_543_181_257_991),
    (0.283_302_302_935_376_4, 0.134_633_359_654_998_2),
    (0.425_562_830_509_184_4, 0.147_762_112_357_376_4),
    (0.574_437_169_490_815_6, 0.147_762_112_357_376_4),
    (0.716_697_697_064_623_6, 0.134_633_359_654_998_2),
    (0.839_704_784_149_512_2, 0.109_543_181_257_991),
    (0.932_531_683_344_492_3, 0.074_725_674_575_290_3),
    (0.986_953_264_258_585_9, 0.033_335_672_154_344_1),
];

impl Values {
    /// `None` when an expression has no numerical value.
    pub fn compile(c: &Context, inputs: &[Expr], outputs: &[Expr]) -> Result<Option<Values>> {
        let mut inputs = inputs.to_vec();
        let mut outputs = outputs.to_vec();
        let mut integrals = vec![];
        if outputs.iter().any(has_integral) {
            let whole = tuple(c, outputs.clone());
            let mut found = atoms_where(&whole, is_integral);
            let all = found.clone();
            found.retain(|e| !all.iter().any(|o| o != e && has(o, e)));
            let own = inputs.clone();
            for e in found {
                let [body, limit] = e.args() else {
                    return Ok(None);
                };
                let [s, a, b] = limit.args() else {
                    return Ok(None);
                };
                // The variable can also occur outside the integral.
                let bound = dummy(c, "s");
                let body = xreplace(body, &[(s.clone(), bound.clone())])?;
                let mut inner = own.clone();
                inner.push(bound);
                let (Some(body), Some(limits)) = (
                    Values::compile(c, &inner, std::slice::from_ref(&body))?,
                    Values::compile(c, &own, &[a.clone(), b.clone()])?,
                ) else {
                    return Ok(None);
                };
                integrals.push(Quadrature { body, limits });
                let name = dummy(c, "J");
                outputs = outputs
                    .iter()
                    .map(|o| xreplace(o, &[(e.clone(), name.clone())]))
                    .collect::<Result<_>>()?;
                inputs.push(name);
            }
        }
        Ok(Program::compile_any(&inputs, &outputs)
            .ok()
            .map(|program| Values { program, integrals }))
    }

    /// The values at a point; `None` when one is not a finite number.
    pub fn at(&self, point: &[Complex64]) -> Option<Vec<Complex64>> {
        let mut inputs = point.to_vec();
        for q in &self.integrals {
            inputs.push(q.at(point)?);
        }
        let out = self.program.evaluate(&inputs).ok()?;
        out.iter().all(|z| z.is_finite()).then_some(out)
    }
}

impl Quadrature {
    fn at(&self, point: &[Complex64]) -> Option<Complex64> {
        let limits = self.limits.at(point)?;
        let (a, b) = (limits[0], limits[1]);
        let mut point = point.to_vec();
        point.push(a);
        let mut sum = |pieces: usize| -> Option<Complex64> {
            let width = (b - a) / pieces as f64;
            let mut out = Complex64::new(0.0, 0.0);
            for i in 0..pieces {
                for (t, w) in RULE {
                    *point.last_mut()? = a + width * (i as f64 + t);
                    out += self.body.at(&point)?[0] * w * width;
                }
            }
            Some(out)
        };
        let mut rough = sum(1)?;
        for pieces in [3, 9] {
            let fine = sum(pieces)?;
            if (rough - fine).norm() < 1e-6 * (1.0 + fine.norm()) {
                return Some(fine);
            }
            rough = fine;
        }
        None
    }
}
