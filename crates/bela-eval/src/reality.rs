//! What each output of a program depends on, and whether it is real.
use crate::{Instruction, Program, Unary};

impl Program {
    /// For each output, whether it is a real number whatever the values of the
    /// inputs, when `real[j]` says that input `j` is real.
    pub fn real_outputs(&self, real: &[bool]) -> Vec<bool> {
        let mut known = Vec::with_capacity(self.register_count());
        known.extend_from_slice(real);
        for instr in &self.code {
            let of = |r: u32| known[r as usize];
            let value = match *instr {
                Instruction::Load(k) => self.machine_literals[k as usize].im == 0.0,
                Instruction::Add(a, b) | Instruction::Mul(a, b) => of(a) && of(b),
                Instruction::PowI(a, _) => of(a),
                Instruction::Pow(..) | Instruction::Numeric(_) => false,
                Instruction::Unary(Unary::Log | Unary::Log1p, _) => false,
                Instruction::Unary(_, a) => of(a),
                Instruction::Elementary(f, a) => f.is_real() || f.keeps_real() && of(a),
                Instruction::Binary(..) => true,
                Instruction::Select(k) => {
                    let [_, a, b] = self.choices[k as usize];
                    of(a) && of(b)
                }
            };
            known.push(value);
        }
        self.outputs.iter().map(|&r| known[r as usize]).collect()
    }

    /// For each output, the inputs that it is computed from.
    pub fn dependencies(&self) -> Vec<Vec<usize>> {
        let words = self.inputs.div_ceil(64);
        let mut sets = vec![0u64; words * self.register_count()];
        for j in 0..self.inputs {
            sets[j * words + j / 64] |= 1 << (j % 64);
        }
        for (i, instr) in self.code.iter().enumerate() {
            let target = (self.inputs + i) * words;
            let mut join = |r: u32| {
                for word in 0..words {
                    sets[target + word] |= sets[r as usize * words + word];
                }
            };
            match *instr {
                Instruction::Load(_) => {}
                Instruction::PowI(a, _)
                | Instruction::Unary(_, a)
                | Instruction::Elementary(_, a) => join(a),
                Instruction::Add(a, b)
                | Instruction::Mul(a, b)
                | Instruction::Pow(a, b)
                | Instruction::Binary(_, a, b) => {
                    join(a);
                    join(b);
                }
                Instruction::Select(k) => self.choices[k as usize].into_iter().for_each(join),
                Instruction::Numeric(k) => self.numeric[k as usize].registers().for_each(join),
            }
        }
        let set = |r: u32| &sets[r as usize * words..][..words];
        let has = |r: u32, j: usize| set(r)[j / 64] >> (j % 64) & 1 == 1;
        let inputs = |&r: &u32| (0..self.inputs).filter(|&j| has(r, j)).collect();
        self.outputs.iter().map(inputs).collect()
    }
}
