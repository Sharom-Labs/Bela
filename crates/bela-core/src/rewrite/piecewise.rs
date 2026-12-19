use super::*;

impl Context {
    /// The `_eval_rewrite_as_Piecewise` methods.
    pub(super) fn piecewise_rule(&self, f: Func, args: &[Expr]) -> Result<Option<Expr>> {
        use crate::assume::{Fact, ask};
        let zero = self.zero();
        let one = self.one();
        let t = self.boolean(true);
        let rel = |k, a: &Expr, b: &Expr| self.relational(k, a, b);
        let x = &args[0];
        Ok(Some(match f {
            // KroneckerDelta: Piecewise((0, Ne(i, j)), (1, True))
            Func::KroneckerDelta if args.len() == 2 => self.rw_piecewise(
                vec![(zero, rel(Compound::Unequality, x, &args[1])?), (one, t)],
                true,
            )?,
            Func::Abs => {
                if ask(x, Fact::ExtendedReal) == Some(true) {
                    self.rw_piecewise(
                        vec![
                            (x.clone(), rel(Compound::GreaterThan, x, &zero)?),
                            (self.neg_(x), t),
                        ],
                        true,
                    )?
                } else if ask(x, Fact::Imaginary) == Some(true) {
                    let i = self.imaginary_unit();
                    let ix = self.rw_mul(&i, x);
                    self.rw_piecewise(
                        vec![
                            (ix.clone(), rel(Compound::GreaterThan, &ix, &zero)?),
                            (self.rw_mul(&self.neg_(&i), x), t),
                        ],
                        true,
                    )?
                } else {
                    return Ok(None);
                }
            }
            Func::Sign => {
                if ask(x, Fact::ExtendedReal) != Some(true) {
                    return Ok(None);
                }
                self.rw_piecewise(
                    vec![
                        (one, rel(Compound::StrictGreaterThan, x, &zero)?),
                        (self.int(-1), rel(Compound::StrictLessThan, x, &zero)?),
                        (zero, t),
                    ],
                    true,
                )?
            }
            Func::Min | Func::Max => {
                // _minmax_as_Piecewise
                let k = if f == Func::Min {
                    Compound::LessThan
                } else {
                    Compound::GreaterThan
                };
                let mut ec = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let c = args[i + 1..]
                        .iter()
                        .map(|b| rel(k, a, b))
                        .collect::<Result<Vec<_>>>()?;
                    ec.push((a.clone(), self.and_or(true, c)?));
                }
                self.rw_piecewise(ec, true)?
            }
            _ => return Ok(None),
        }))
    }
}
