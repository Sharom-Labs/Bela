//! Private column interpreter plan. The public IR and scalar tape are unchanged.
use super::{Binary, Elementary, Instruction, Program, Register, Unary, execute::Scalar};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Operation {
    Load(u32),
    Add(Register, Register),
    Mul(Register, Register),
    Pow(Register, Register),
    PowI(Register, i32),
    Unary(Unary, Register),
    Elementary(Elementary, Register),
    Binary(Binary, Register, Register),
    Select(Register, Register, Register),
    Numeric(u32),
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

impl Operation {
    /// The registers it reads.
    fn operands(&mut self) -> [Option<&mut Register>; 3] {
        match self {
            Self::Load(_) | Self::Numeric(_) => [None, None, None],
            Self::PowI(a, _) | Self::Unary(_, a) | Self::Elementary(_, a) | Self::Square(a) => {
                [Some(a), None, None]
            }
            Self::Add(a, b)
            | Self::Mul(a, b)
            | Self::Pow(a, b)
            | Self::Binary(_, a, b)
            | Self::AddSinCos { a, b, .. } => [Some(a), Some(b), None],
            Self::ProductSum { a, b, c, .. } | Self::Select(a, b, c) => [Some(a), Some(b), Some(c)],
            Self::SinCos { source, .. } => [Some(source), None, None],
        }
    }

    /// The registers it writes besides its own.
    fn more_results(&mut self) -> [Option<&mut Register>; 2] {
        match self {
            Self::AddSinCos { sin, cos, .. } => [Some(sin), Some(cos)],
            Self::SinCos { other, .. } => [Some(other), None],
            _ => [None, None],
        }
    }
}

/// The operations by rows: the inputs have the first ones, and a row is used
/// again when its value isn't needed any more.
#[derive(Debug, Default)]
pub(crate) struct BatchPlan {
    ops: Vec<(usize, Operation, Option<usize>)>,
    copies: Vec<(usize, usize)>,
    rows: usize,
    /// The inputs that anything reads.
    used: Vec<bool>,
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
                // The inputs of a `Numeric` always stay.
                Instruction::Load(_) | Instruction::Numeric(_) => {}
                Add(a, b) | Mul(a, b) | Instruction::Pow(a, b) | Instruction::Binary(_, a, b) => {
                    count(a);
                    count(b);
                }
                PowI(a, _) | U(_, a) | Instruction::Elementary(_, a) => count(a),
                Instruction::Select(k) => program.choices[k as usize].into_iter().for_each(count),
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
                    Instruction::Elementary(f, a) => Operation::Elementary(f, a),
                    Instruction::Binary(f, a, b) => Operation::Binary(f, a, b),
                    Instruction::Select(k) => {
                        let [a, b, c] = program.choices[k as usize];
                        Operation::Select(a, b, c)
                    }
                    Instruction::Numeric(k) => Operation::Numeric(k),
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
        let ops = ops.into_iter().enumerate().filter_map(|(i, op)| {
            let dst = program.inputs + i;
            Some((dst, op?, direct[dst]))
        });
        let copies = program
            .outputs
            .iter()
            .enumerate()
            .filter_map(|(column, &r)| {
                let r = r as usize;
                direct[r].is_none().then_some((column, r))
            });
        let mut plan = Self {
            ops: ops.collect(),
            copies: copies.collect(),
            rows: 0,
            used: vec![false; program.inputs],
        };
        plan.assign_rows(program);
        plan
    }

    /// Replace the registers by rows.
    fn assign_rows(&mut self, program: &Program) {
        let mut last = vec![0; program.register_count()];
        for (i, (_, op, _)) in self.ops.iter_mut().enumerate() {
            for r in op.operands().into_iter().flatten() {
                last[*r as usize] = i;
                if let Some(used) = self.used.get_mut(*r as usize) {
                    *used = true;
                }
            }
            if let Operation::Numeric(k) = op {
                for r in program.numeric[*k as usize].registers() {
                    self.used[r as usize] = true;
                }
            }
        }
        for &(_, r) in &self.copies {
            last[r] = usize::MAX;
            if let Some(used) = self.used.get_mut(r) {
                *used = true;
            }
        }
        let mut row: Vec<Option<usize>> = vec![None; program.register_count()];
        for (r, row) in row[..program.inputs].iter_mut().enumerate() {
            *row = Some(r);
        }
        self.rows = program.inputs;
        let mut free: Vec<usize> = Vec::new();
        for (i, (dst, op, direct)) in self.ops.iter_mut().enumerate() {
            let mut done: Vec<usize> = Vec::new();
            for r in op.operands().into_iter().flatten() {
                let register = *r as usize;
                *r = row[register].expect("computed before") as Register;
                if last[register] <= i && register >= program.inputs {
                    done.push(register);
                }
            }
            let mut result = |register: usize| {
                let next = free.pop().unwrap_or_else(|| {
                    self.rows += 1;
                    self.rows - 1
                });
                row[register] = Some(next);
                if last[register] <= i {
                    done.push(register);
                }
                next
            };
            if direct.is_none() {
                *dst = result(*dst);
            }
            for r in op.more_results().into_iter().flatten() {
                *r = result(*r as usize) as Register;
            }
            // Only now: a result never has the row of an operand.
            free.extend(done.into_iter().filter_map(|r| row[r].take()));
        }
        for (_, r) in &mut self.copies {
            *r = row[*r].expect("computed before");
        }
    }

    pub(crate) fn rows(&self) -> usize {
        self.rows
    }

    pub(crate) fn used(&self, input: usize) -> bool {
        self.used[input]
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
pub(crate) fn tile_width<T: Scalar>(rows: usize) -> usize {
    const BUDGET: usize = 128 * 1024;
    let lane_bytes = rows.max(1).saturating_mul(std::mem::size_of::<T>());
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
        assert!(
            ops.iter()
                .any(|(_, op, _)| matches!(op, Operation::AddSinCos { .. }))
        );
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

    #[test]
    fn rows_are_used_again() {
        let c = Context::new();
        let (x, y) = (c.symbol("x"), c.symbol("y"));
        let mut chain = vec![&x + &y];
        for _ in 1..300 {
            let e = chain.last().unwrap();
            chain.push((e.sin() + e.cos().powi(2)) * &x);
        }
        let outputs = [chain[299].clone(), chain[7].clone(), x.clone()];
        let p = Program::compile(&[x, y], &outputs).unwrap();
        assert!(p.register_count() > 1000 && p.batch.rows() < 12);
        let points = [[0.25, 1.5, -0.75], [2.0, -0.5, 0.125]];
        let mut result = [[0.0; 3]; 3];
        let [a, b, c] = &mut result;
        let columns = points.each_ref().map(|p| p.as_slice());
        let mut scratch = Scratch::default();
        p.evaluate_batch_into(3, &columns, &mut [a, b, c], &mut scratch)
            .unwrap();
        for i in 0..3 {
            let single = p.evaluate(&[points[0][i], points[1][i]]).unwrap();
            for (column, value) in result.iter().zip(single) {
                assert!((column[i] - value).abs() <= 1e-9 * value.abs(), "{i}");
            }
        }
    }
}
