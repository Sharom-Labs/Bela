//! Private column interpreter plan. The public IR and scalar tape are unchanged.
use super::{Instruction, Program, Register, Unary, execute::Scalar};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Operation {
    Load(u32),
    Add(Register, Register),
    Mul(Register, Register),
    Pow(Register, Register),
    PowI(Register, i32),
    Unary(Unary, Register),
    /// `(a*b) + c` or `c + (a*b)`, *not* an FMA.
    ProductSum {
        a: Register,
        b: Register,
        c: Register,
        product_first: bool,
    },
    Square(Register),
    AddSinCos {
        a: Register,
        b: Register,
        sin: Register,
        cos: Register,
    },
    /// Destinations can be far apart, but share one input and one lane loop.
    SinCos {
        source: Register,
        other: Register,
        sin_first: bool,
    },
}

#[derive(Debug, Default)]
pub(crate) struct BatchPlan {
    ops: Vec<(usize, Operation, Option<usize>)>,
    copies: Vec<(usize, usize)>,
}

impl BatchPlan {
    pub(crate) fn build(program: &Program) -> Self {
        use super::Unary::{Cos, Sin};
        use Instruction::{Add, Mul, PowI, Unary as U};
        let mut uses = vec![0u8; program.register_count()];
        for instr in &program.code {
            let mut count = |r: Register| {
                let n = &mut uses[r as usize];
                *n = n.saturating_add(1);
            };
            match *instr {
                Instruction::Load(_) => {}
                Add(a, b) | Mul(a, b) | Instruction::Pow(a, b) => {
                    count(a);
                    count(b);
                }
                PowI(a, _) | U(_, a) => count(a),
            }
        }
        // Terminal, uniquely returned registers can write directly to their
        // caller-owned output column. Others must still have a scratch value.
        let mut direct = vec![None; uses.len()];
        for (column, &r) in program.outputs.iter().enumerate() {
            let r = r as usize;
            direct[r] = (uses[r] == 0 && r >= program.inputs).then_some(column);
            uses[r] = u8::MAX;
        }
        let mut ops: Vec<_> = program
            .code
            .iter()
            .copied()
            .map(|op| {
                Some(match op {
                    PowI(a, 2) => Operation::Square(a),
                    PowI(a, e) => Operation::PowI(a, e),
                    Add(a, b) => Operation::Add(a, b),
                    Mul(a, b) => Operation::Mul(a, b),
                    U(op, a) => Operation::Unary(op, a),
                    Instruction::Load(k) => Operation::Load(k),
                    Instruction::Pow(a, b) => Operation::Pow(a, b),
                })
            })
            .collect();
        // Absorb an exclusively used product into its sum. Its operands
        // remain live until the sum; the removed intermediate is never read.
        for (i, &instr) in program.code.iter().enumerate() {
            let Add(a, b) = instr else { continue };
            for (prod, c, product_first) in [(a, b, true), (b, a, false)] {
                let r = prod as usize;
                if r < program.inputs || uses[r] != 1 {
                    continue;
                }
                let j = r - program.inputs;
                let (a, b) = match program.code[j] {
                    Mul(a, b) => (a, b),
                    PowI(a, 2) => (a, a),
                    _ => continue,
                };
                ops[j] = None;
                ops[i] = Some(Operation::ProductSum {
                    a,
                    b,
                    c,
                    product_first,
                });
                break;
            }
        }
        // Both trig results depend only on `source`, available at the
        // earlier instruction. Emit then, so all original users are dominated.
        let mut pending = vec![None::<(usize, bool)>; uses.len()];
        for (i, &instr) in program.code.iter().enumerate() {
            let U(f @ (Sin | Cos), source) = instr else {
                continue;
            };
            let sin = f == Sin;
            let slot = &mut pending[source as usize];
            if let Some((j, sin_first)) = *slot {
                if sin_first != sin {
                    let first = (j + program.inputs) as Register;
                    let second = (i + program.inputs) as Register;
                    if let Some(src) = (source as usize)
                        .checked_sub(program.inputs)
                        .filter(|&src| matches!(ops[src], Some(Operation::Add(..))))
                    {
                        let Some(Operation::Add(a, b)) = ops[src] else {
                            unreachable!()
                        };
                        let (sin, cos) = if sin_first {
                            (first, second)
                        } else {
                            (second, first)
                        };
                        ops[src] = Some(Operation::AddSinCos { a, b, sin, cos });
                        direct[source as usize] = None;
                        ops[j] = None;
                    } else {
                        ops[j] = Some(Operation::SinCos {
                            source,
                            other: second,
                            sin_first,
                        });
                    }
                    direct[j + program.inputs] = None;
                    direct[i + program.inputs] = None;
                    ops[i] = None;
                    *slot = None;
                }
            } else {
                *slot = Some((i, sin));
            }
        }
        Self {
            ops: ops
                .into_iter()
                .enumerate()
                .filter_map(|(i, op)| {
                    let dst = program.inputs + i;
                    Some((dst, op?, direct[dst]))
                })
                .collect(),
            copies: program
                .outputs
                .iter()
                .enumerate()
                .filter_map(|(column, &r)| {
                    let r = r as usize;
                    direct[r].is_none().then_some((column, r))
                })
                .collect(),
        }
    }

    pub(crate) fn ops(&self) -> &[(usize, Operation, Option<usize>)] {
        &self.ops
    }

    pub(crate) fn copies(&self) -> &[(usize, usize)] {
        &self.copies
    }
}

/// Budget all columns together; use wider tiles for tiny tapes so setup and
/// dispatch are amortized, but don't scale the working set with batch length.
pub(crate) fn tile_width<T: Scalar>(registers: usize) -> usize {
    const BUDGET: usize = 128 * 1024;
    let lane_bytes = registers.max(1).saturating_mul(std::mem::size_of::<T>());
    (BUDGET / lane_bytes / 8 * 8).clamp(8, super::TILE_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scratch;
    use bela_core::Context;

    #[test]
    fn plan_pairs_nonadjacent_trig_and_fuses_only_private_products() {
        let c = Context::new();
        let (x, y, z) = (c.symbol("x"), c.symbol("y"), c.symbol("z"));
        let angle = &x + &y;
        let shared = &x * &y;
        let outputs = [
            angle.cos(),
            &shared + &z,
            shared.sin(),
            x.powi(2) + &y,
            angle.sin(),
        ];
        let p = Program::compile(&[x, y, z], &outputs).unwrap();
        let ops = p.batch.ops();
        assert_eq!(ops.len() + 3, p.instructions().len());
        assert!(ops.iter().any(|(_, op, _)| matches!(
            op,
            Operation::AddSinCos { sin, cos, .. } if cos < sin
        )));
        assert!(
            ops.iter()
                .any(|(_, op, _)| matches!(op, Operation::ProductSum { a, b, .. } if a == b))
        );
        assert!(
            ops.iter()
                .any(|(_, op, _)| matches!(op, Operation::Mul(0, 1) | Operation::Mul(1, 0)))
        );

        // Includes signed zeros, nonfinite values, genuine rounding, and a
        // partial tile. The arithmetic fusion must not contract to an FMA.
        let n = super::super::TILE_WIDTH + 3;
        let xs: Vec<_> = (0..n)
            .map(|i| [-0.0, f64::INFINITY, 1.0 + f64::EPSILON, i as f64 / 3.0][i % 4])
            .collect();
        let ys: Vec<_> = (0..n)
            .map(|i| {
                [
                    -0.0,
                    f64::NEG_INFINITY,
                    -(1.0 + 2.0 * f64::EPSILON),
                    -(i as f64) / 6.0,
                ][i % 4]
            })
            .collect();
        let zs = vec![0.25; n];
        let mut result = [(); 5].map(|_| vec![0.0; n]);
        let mut scratch = Scratch::default();
        p.evaluate_batch_into(
            n,
            &[&xs, &ys, &zs],
            &mut result.each_mut().map(Vec::as_mut_slice),
            &mut scratch,
        )
        .unwrap();
        for i in 0..n {
            let want = p.evaluate(&[xs[i], ys[i], zs[i]]).unwrap();
            for (j, &v) in want.iter().enumerate() {
                let got = result[j][i];
                if v.is_nan() {
                    assert!(got.is_nan());
                } else if matches!(j, 0 | 4) && v != 0.0 {
                    assert!((got - v).abs() <= 2.0 * f64::EPSILON);
                } else {
                    assert_eq!(got.to_bits(), v.to_bits());
                }
            }
        }
    }
}
