//! Compile bela scalar expression DAGs into immutable numeric programs.
//!
//! Stage 1 is a safe Rust interpreter, not an exact or certified evaluator.
//! See `docs/design/compiled-evaluator.md` for the numerical contract.
//!
//! ```
//! use bela_core::Context;
//! use bela_eval::{JacobianProgram, Scratch};
//!
//! let ctx = Context::new();
//! let x = ctx.symbol("x");
//! let f = x.powi(2);
//! let kernel = JacobianProgram::compile(&[x], &[f])?;
//! let mut scratch = Scratch::default();
//! let (mut residual, mut derivative) = ([0.0; 3], [0.0; 3]);
//! kernel.program().evaluate_batch_into(
//!     3, &[&[1.0, 2.0, 3.0]], &mut [&mut residual, &mut derivative], &mut scratch,
//! )?;
//! assert_eq!(residual, [1.0, 4.0, 9.0]);
//! assert_eq!(derivative, [2.0, 4.0, 6.0]);
//! # Ok::<(), bela_core::Error>(())
//! ```
#![forbid(unsafe_code)]

mod batch;
mod complex;
mod condition;
mod dag_codegen;
pub use dag_codegen::JacobianCodegen;
mod elementary;
mod emit;
mod execute;
mod lower;
mod numeric;
mod reality;
pub mod stability;

use bela_core::{Expr, Special, number::Number};
pub use elementary::{Binary, Elementary};
pub use execute::{Scalar, Scratch, TILE_WIDTH};
pub use num_complex::Complex64;

/// Register references are zero-based. Inputs occupy the first registers;
/// instruction `i` defines register `input_count + i`.
pub type Register = u32;

/// Unary primitives shared by the numeric interpreter and future backends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unary {
    Sin,
    Cos,
    Tan,
    Sinh,
    Cosh,
    Tanh,
    Exp,
    Log,
    Log1p,
    Expm1,
}

/// One instruction. Operands, except literal indices and exponents, are
/// references to strictly earlier registers. The destination is implicit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Instruction {
    Load(u32),
    Add(Register, Register),
    Mul(Register, Register),
    Pow(Register, Register),
    PowI(Register, i32),
    Unary(Unary, Register),
    /// Only in programs from [`Program::compile_any`], as the ones below.
    Elementary(Elementary, Register),
    Binary(Binary, Register, Register),
    /// One of two registers, by the choice of this index in
    /// [`Program::choices`].
    Select(u32),
    /// The value of an expression by `N`, from the inputs themselves.
    Numeric(u32),
}

/// Symbolic literal data, independent of machine rounding. A `Number::Float`
/// retains its original precision and value rather than being rounded again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Literal {
    Number(Number),
    Constant(Special),
}

/// Read-only register tape. Construct it with [`Program::compile`].
#[derive(Debug)]
pub struct Program {
    inputs: usize,
    code: Vec<Instruction>,
    literals: Vec<Literal>,
    machine_literals: Vec<Complex64>,
    numeric: Vec<numeric::Numeric>,
    choices: Vec<[Register; 3]>,
    outputs: Vec<Register>,
    requires_complex: bool,
    batch: batch::BatchPlan,
}

impl Program {
    pub fn input_count(&self) -> usize {
        self.inputs
    }

    pub fn register_count(&self) -> usize {
        self.inputs + self.code.len()
    }

    pub fn instructions(&self) -> &[Instruction] {
        &self.code
    }

    pub fn literals(&self) -> &[Literal] {
        &self.literals
    }

    /// The registers of each [`Instruction::Select`]: its value is the second
    /// one if the first one is true (not zero), else the third, and NaN if the
    /// first one is NaN.
    pub fn choices(&self) -> &[[Register; 3]] {
        &self.choices
    }

    pub fn output_registers(&self) -> &[Register] {
        &self.outputs
    }

    /// Whether some values come from `N`, which can be stopped.
    pub fn has_numeric(&self) -> bool {
        !self.numeric.is_empty()
    }

    pub fn requires_complex(&self) -> bool {
        self.requires_complex
    }
}

/// A residual vector and its symbolic Jacobian in one program. If there are
/// `m` residuals and `n` inputs, outputs `0..m` are residuals and the next
/// `m*n` outputs are derivatives in row-major order, including in batch mode.
#[derive(Debug)]
pub struct JacobianProgram {
    program: Program,
    residuals: usize,
}

impl JacobianProgram {
    pub fn program(&self) -> &Program {
        &self.program
    }

    /// `(number of residuals, number of inputs)`.
    pub fn shape(&self) -> (usize, usize) {
        (self.residuals, self.program.input_count())
    }
}

pub mod regression;
