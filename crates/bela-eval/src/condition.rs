//! `Piecewise` and the conditions in it. All its values are computed, and the
//! first true condition selects one, so that the others don't matter.
use bela_core::{Compound, Expr, Node, Result, Special};

use crate::lower::Compiler;
use crate::{Binary, Elementary, Instruction, Register};

/// Whether [`Compiler::condition`] knows it.
pub(crate) fn known(head: Compound) -> bool {
    use Compound::*;
    matches!(
        head,
        ExprCondPair
            | Equality
            | Unequality
            | StrictLessThan
            | LessThan
            | StrictGreaterThan
            | GreaterThan
            | And
            | Or
            | Not
            | Xor
            | Implies
            | Equivalent
            | Nand
            | Nor
            | Xnor
            | ITE
    )
}

impl Compiler {
    /// NaN if no condition is true.
    pub(crate) fn piecewise(&mut self, expr: &Expr, pairs: &[Expr]) -> Result<Register> {
        let mut value = None;
        for pair in pairs.iter().rev() {
            let [e, condition] = pair.args() else {
                return Err(crate::lower::unsupported(pair));
            };
            if matches!(condition.node(), Node::Special(Special::True)) {
                value = Some(self.regs[e]);
                continue;
            }
            let otherwise = match value {
                Some(value) => value,
                None => self.nan(expr)?,
            };
            value = Some(self.select(self.regs[condition], self.regs[e], otherwise)?);
        }
        match value {
            Some(value) => Ok(value),
            None => self.nan(expr),
        }
    }

    fn nan(&mut self, like: &Expr) -> Result<Register> {
        let nan = like.context().special(Special::NaN);
        if let Some(&reg) = self.regs.get(&nan) {
            return Ok(reg);
        }
        let reg = self.lower_node(&nan)?;
        self.regs.insert(nan, reg);
        Ok(reg)
    }

    /// The register of a truth value. That of a pair of a `Piecewise`, which
    /// is never read, is the one of its value.
    pub(crate) fn condition(&mut self, head: Compound, args: &[Expr]) -> Result<Register> {
        use Compound as C;
        let regs: Vec<_> = args.iter().map(|e| self.regs[e]).collect();
        match (head, &regs[..]) {
            (C::ExprCondPair, &[value, _]) => Ok(value),
            (C::Equality, &[a, b]) => self.compare(Binary::Equal, a, b),
            (C::Unequality, &[a, b]) => self.compare(Binary::Unequal, a, b),
            (C::StrictLessThan, &[a, b]) | (C::StrictGreaterThan, &[b, a]) => {
                self.compare(Binary::Less, a, b)
            }
            (C::LessThan, &[a, b]) | (C::GreaterThan, &[b, a]) => {
                self.compare(Binary::LessEqual, a, b)
            }
            (C::Not, &[a]) => self.not(a),
            (C::Implies, &[a, b]) => {
                let a = self.not(a)?;
                self.binary(Binary::Or, a, b)
            }
            (C::ITE, &[a, b, c]) => self.select(a, b, c),
            (C::And, [first, rest @ ..]) => self.all(Binary::And, *first, rest),
            (C::Or, [first, rest @ ..]) => self.all(Binary::Or, *first, rest),
            (C::Xor, [first, rest @ ..]) => self.all(Binary::Xor, *first, rest),
            (C::Nand, [first, rest @ ..]) => {
                let value = self.all(Binary::And, *first, rest)?;
                self.not(value)
            }
            (C::Nor, [first, rest @ ..]) => {
                let value = self.all(Binary::Or, *first, rest)?;
                self.not(value)
            }
            (C::Xnor, [first, rest @ ..]) => {
                let value = self.all(Binary::Xor, *first, rest)?;
                self.not(value)
            }
            // All true or none.
            (C::Equivalent, [first, rest @ ..]) => {
                let every = self.all(Binary::And, *first, rest)?;
                let some = self.all(Binary::Or, *first, rest)?;
                let none = self.not(some)?;
                self.binary(Binary::Or, every, none)
            }
            _ => Err(bela_core::Error::Unsupported(
                "a condition of this form".into(),
            )),
        }
    }

    fn all(&mut self, f: Binary, first: Register, rest: &[Register]) -> Result<Register> {
        rest.iter().try_fold(first, |a, &b| self.binary(f, a, b))
    }

    /// In real arithmetic a number that isn't real is NaN. Nothing is known
    /// about it, where a comparison with an argument that is NaN is false.
    fn compare(&mut self, f: Binary, a: Register, b: Register) -> Result<Register> {
        let real = self
            .program
            .real_registers(&vec![true; self.program.inputs]);
        let mut value = self.binary(f, a, b)?;
        for side in [a, b] {
            if !real[side as usize] {
                value = self.binary(Binary::IfKnown, value, side)?;
            }
        }
        Ok(value)
    }

    fn binary(&mut self, f: Binary, a: Register, b: Register) -> Result<Register> {
        self.shared(Instruction::Binary(f, a, b))
    }

    fn not(&mut self, a: Register) -> Result<Register> {
        self.shared(Instruction::Elementary(Elementary::Not, a))
    }
}
