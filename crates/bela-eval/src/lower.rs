use bela_core::diff::diff_many;
use bela_core::hash::ExprMap;
use bela_core::{Compound, Error, Func, Node, Result};
use std::collections::HashMap;

use crate::elementary::{Elementary, Form, binary, form};
use crate::numeric::Numeric;

use super::{
    Complex64, Expr, Instruction, JacobianProgram, Literal, Program, Register, Special, Unary,
};

impl Program {
    /// Lower one or more symbolic scalar outputs with structural CSE, shared
    /// across the output roots. Arguments are distinct commutative symbols in
    /// caller-specified order; everything must belong to one kernel context.
    pub fn compile(inputs: &[Expr], outputs: &[Expr]) -> Result<Self> {
        let mut compiler = Compiler::new(inputs)?;
        compiler.outputs(outputs)?;
        Ok(compiler.finish())
    }

    /// As [`Program::compile`], for all functions with a numerical value.
    /// Those without a machine version are computed by `N`, which needs the
    /// numerical evaluator installed and takes microseconds for each value.
    /// An input can be a function or derivative too. [`Error::Unsupported`]
    /// has the first expression that has no value.
    pub fn compile_any(inputs: &[Expr], outputs: &[Expr]) -> Result<Self> {
        let mut names = ExprMap::default();
        for input in inputs {
            if matches!(
                input.node(),
                Node::Apply(..) | Node::Compound(Compound::Derivative, _)
            ) && bela_core::assume::commutes(input)
            {
                names.insert(input.clone(), input.context().dummy(Some("x"), &[], None)?);
            }
        }
        let renamed;
        let (inputs, outputs) = if names.is_empty() {
            (inputs, outputs)
        } else {
            renamed = (
                bela_core::subs::xreplace_raw(inputs, &names)?,
                bela_core::subs::xreplace_raw(outputs, &names)?,
            );
            (&renamed.0[..], &renamed.1[..])
        };
        let mut compiler = Compiler::new(inputs)?;
        compiler.any = true;
        compiler.outputs(outputs)?;
        Ok(compiler.finish())
    }
}

/// The error for an expression without a numerical value.
pub(crate) fn unsupported(e: &Expr) -> Error {
    const LENGTH: usize = 60;
    let mut text = e.to_string();
    if let Some((end, _)) = text.char_indices().nth(LENGTH) {
        text.truncate(end);
        text.push_str("...");
    }
    Error::Unsupported(text)
}

impl JacobianProgram {
    /// Compile a supplied symbolic Jacobian (one row per residual) together
    /// with the residual vector. `jacobian[i][j]` corresponds to `inputs[j]`.
    pub fn from_symbolic(
        inputs: &[Expr],
        residuals: &[Expr],
        jacobian: &[Vec<Expr>],
    ) -> Result<Self> {
        if jacobian.len() != residuals.len() || jacobian.iter().any(|row| row.len() != inputs.len())
        {
            return Err(Error::InvalidArgument(
                "Jacobian shape does not match residuals and inputs".into(),
            ));
        }
        let mut compiler = Compiler::new(inputs)?;
        compiler.outputs(residuals.iter().chain(jacobian.iter().flatten()))?;
        Ok(Self {
            program: compiler.finish(),
            residuals: residuals.len(),
        })
    }

    /// Differentiate symbolically (one shared DAG pass per input) before
    /// compiling. Use [`Self::from_symbolic`] to provide precomputed entries.
    pub fn compile(inputs: &[Expr], residuals: &[Expr]) -> Result<Self> {
        // Reject unsupported residual expressions before invoking symbolic
        // differentiation (in particular user-defined functions).
        let mut compiler = Compiler::new(inputs)?;
        compiler.outputs(residuals)?;
        if !inputs.is_empty() && !residuals.is_empty() {
            let mut rows = vec![Vec::with_capacity(inputs.len()); residuals.len()];
            for input in inputs {
                for (row, derivative) in rows.iter_mut().zip(diff_many(residuals, input)?) {
                    row.push(derivative);
                }
            }
            compiler.outputs(rows.iter().flatten())?;
        }
        Ok(Self {
            program: compiler.finish(),
            residuals: residuals.len(),
        })
    }
}

fn check_context(first: &Expr, e: &Expr) -> Result<()> {
    if !first.same_context(e) {
        return Err(Error::ContextMismatch);
    }
    Ok(())
}

fn index(i: usize) -> Result<u32> {
    u32::try_from(i)
        .map_err(|_| Error::Overflow("numeric evaluator register or literal index".into()))
}

fn input_registers(inputs: &[Expr]) -> Result<ExprMap<Register>> {
    index(inputs.len())?;
    let mut regs = ExprMap::default();
    for (i, input) in inputs.iter().enumerate() {
        check_context(&inputs[0], input)?;
        if !matches!(input.node(), Node::Symbol(_)) || !bela_core::assume::commutes(input) {
            return Err(Error::InvalidArgument(
                "evaluator inputs must be commutative symbols".into(),
            ));
        }
        if regs.insert(input.clone(), index(i)?).is_some() {
            return Err(Error::InvalidArgument(
                "duplicate evaluator input symbol".into(),
            ));
        }
    }
    Ok(regs)
}

pub(crate) fn compile_primal(inputs: &[Expr], outputs: &[Expr]) -> Result<Program> {
    let mut compiler = Compiler::new(inputs)?;
    compiler.reorder = true;
    compiler.outputs(outputs)?;
    Ok(compiler.program)
}

pub(crate) struct Compiler {
    reorder: bool,
    /// Take functions without an instruction of their own too.
    any: bool,
    pub(crate) program: Program,
    anchor: Option<Expr>,
    pub(crate) regs: ExprMap<Register>,
    inputs: ExprMap<Register>,
    stack: Vec<(Expr, bool)>,
    arithmetic: HashMap<Instruction, Register>,
    choices: HashMap<[Register; 3], u32>,
}

impl Compiler {
    fn new(inputs: &[Expr]) -> Result<Self> {
        Ok(Self {
            reorder: false,
            any: false,
            regs: input_registers(inputs)?,
            inputs: input_registers(inputs)?,
            program: Program {
                inputs: inputs.len(),
                code: Vec::new(),
                literals: Vec::new(),
                machine_literals: Vec::new(),
                numeric: Vec::new(),
                choices: Vec::new(),
                outputs: Vec::new(),
                requires_complex: false,
                batch: Default::default(),
            },
            anchor: inputs.first().cloned(),
            stack: Vec::new(),
            arithmetic: HashMap::new(),
            choices: HashMap::new(),
        })
    }

    fn finish(mut self) -> Program {
        self.program.requires_complex |= self.program.has_complex_constant();
        self.program.batch = super::batch::BatchPlan::build(&self.program);
        self.program
    }

    fn outputs<'a>(&mut self, roots: impl IntoIterator<Item = &'a Expr>) -> Result<()> {
        for root in roots {
            check_context(self.anchor.get_or_insert_with(|| root.clone()), root)?;
            let reg = self.lower(root)?;
            self.program.outputs.push(reg);
        }
        Ok(())
    }

    fn emit(&mut self, instr: Instruction) -> Result<Register> {
        let reg = self.program.register_count();
        // Bound the *count* so register_count itself cannot overflow even on
        // a 32-bit host; output indices always fit in a u32.
        index(reg.checked_add(1).ok_or(Error::Memory)?)?;
        self.program.code.push(instr);
        index(reg)
    }

    fn literal(&mut self, literal: Literal, value: Complex64) -> Result<Register> {
        if !value.is_finite() && !matches!(literal, Literal::Constant(_)) {
            return Err(Error::Overflow(
                "numeric evaluator literal is not finite in f64".into(),
            ));
        }
        let instr = Instruction::Load(index(self.program.literals.len())?);
        self.program.literals.push(literal);
        self.program.machine_literals.push(value);
        self.program.requires_complex |= value.im != 0.0;
        self.emit(instr)
    }

    fn lower(&mut self, root: &Expr) -> Result<Register> {
        self.stack.push((root.clone(), false));
        while let Some((expr, expanded)) = self.stack.pop() {
            if self.regs.contains_key(&expr) {
                continue;
            }
            if expanded {
                let reg = self.lower_node(&expr)?;
                self.regs.insert(expr, reg);
                continue;
            }
            let children = match expr.node() {
                Node::Number(_) | Node::Special(_) | Node::Add(_) | Node::Mul(_) => expr.args(),
                Node::Pow([base, e]) if small_integer(e).is_some() => std::slice::from_ref(base),
                Node::Pow(_) => expr.args(),
                Node::Func(f, args) if args.len() == 1 && unary(*f).is_some() => args,
                Node::Func(f, args)
                    if self.any
                        && (args.len() == 1 && form(*f).is_some()
                            || args.len() > 1 && binary(*f).is_some()) =>
                {
                    args
                }
                Node::Func(Func::Piecewise, args) if self.any => args,
                Node::Compound(head, args) if self.any && crate::condition::known(*head) => args,
                Node::Func(..) if self.any => &[],
                _ if self.any => return Err(unsupported(&expr)),
                Node::Symbol(s) => {
                    return Err(Error::InvalidArgument(format!(
                        "unbound evaluator symbol {}",
                        s.name()
                    )));
                }
                _ => {
                    return Err(Error::Unsupported(
                        "expression head not supported by numeric evaluator".into(),
                    ));
                }
            };
            self.stack.push((expr.clone(), true));
            self.stack.extend(
                children
                    .iter()
                    .rev()
                    .filter(|e| !self.regs.contains_key(*e))
                    .cloned()
                    .map(|e| (e, false)),
            );
        }
        Ok(self.regs[root])
    }

    pub(crate) fn lower_node(&mut self, expr: &Expr) -> Result<Register> {
        match expr.node() {
            Node::Number(n) => {
                self.literal(Literal::Number(n.clone()), Complex64::new(n.to_f64(), 0.0))
            }
            Node::Special(s) => {
                let value = match s {
                    Special::ImaginaryUnit => Complex64::i(),
                    Special::Pi => std::f64::consts::PI.into(),
                    Special::E => std::f64::consts::E.into(),
                    Special::Infinity if self.any => f64::INFINITY.into(),
                    Special::NegativeInfinity if self.any => f64::NEG_INFINITY.into(),
                    Special::NaN if self.any => f64::NAN.into(),
                    Special::True if self.any => 1.0.into(),
                    Special::False if self.any => 0.0.into(),
                    _ if self.any => crate::numeric::constant(expr)?,
                    _ => {
                        return Err(Error::Unsupported(format!(
                            "evaluator constant {}",
                            s.name()
                        )));
                    }
                };
                self.literal(Literal::Constant(*s), value)
            }
            Node::Add(args) => self.fold_node(args, false),
            Node::Mul(args) => self.fold_node(args, true),
            Node::Pow([b, e]) => match (small_integer(e), half(e).filter(|_| self.any)) {
                (Some(n), _) => self.emit(Instruction::PowI(self.regs[b], n)),
                (None, None) => self.emit(Instruction::Pow(self.regs[b], self.regs[e])),
                (None, Some(sign)) => {
                    let sqrt = Instruction::Elementary(Elementary::Sqrt, self.regs[b]);
                    let sqrt = self.shared(sqrt)?;
                    if sign > 0 {
                        Ok(sqrt)
                    } else {
                        self.emit(Instruction::PowI(sqrt, -1))
                    }
                }
            },
            Node::Func(f, args) if args.len() == 1 && unary(*f).is_some() => {
                self.emit(Instruction::Unary(unary(*f).unwrap(), self.regs[&args[0]]))
            }
            Node::Func(Func::Piecewise, pairs) => self.piecewise(expr, pairs),
            Node::Compound(head, args) => self.condition(*head, args),
            Node::Func(f, args) => match (form(*f), binary(*f)) {
                (Some(form), _) if args.len() == 1 => {
                    let x = self.regs[&args[0]];
                    match form {
                        Form::Of(f) => self.shared(Instruction::Elementary(f, x)),
                        Form::OneOver(f) => {
                            let value = self.shared(Instruction::Unary(f, x))?;
                            self.shared(Instruction::PowI(value, -1))
                        }
                        Form::OfInverse(f) => {
                            let inverse = self.shared(Instruction::PowI(x, -1))?;
                            self.shared(Instruction::Elementary(f, inverse))
                        }
                    }
                }
                (_, Some(f)) if args.len() > 1 => {
                    let first = self.regs[&args[0]];
                    args[1..].iter().try_fold(first, |value, arg| {
                        self.shared(Instruction::Binary(f, value, self.regs[arg]))
                    })
                }
                _ => {
                    let numeric = Numeric::new(expr, &self.inputs)?;
                    self.program.requires_complex |= numeric.complex;
                    let k = index(self.program.numeric.len())?;
                    self.program.numeric.push(numeric);
                    self.emit(Instruction::Numeric(k))
                }
            },
            _ => unreachable!("lowering only schedules supported expression heads"),
        }
    }

    fn fold_node(&mut self, args: &[Expr], multiply: bool) -> Result<Register> {
        let op = if multiply {
            Instruction::Mul
        } else {
            Instruction::Add
        };
        if self.reorder && args.len() > 2 {
            let mut args = args.to_vec();
            args.sort_by_key(|expr| match expr.node() {
                Node::Number(_) => (2, std::cmp::Reverse(0), 0),
                Node::Symbol(_) if !multiply => (1, std::cmp::Reverse(0), self.regs[expr]),
                _ => (
                    0,
                    std::cmp::Reverse(if multiply {
                        0
                    } else {
                        expression_weight(expr, 4)
                    }),
                    0,
                ),
            });
            self.fold(&args, op)
        } else {
            self.fold(args, op)
        }
    }

    fn fold(
        &mut self,
        args: &[Expr],
        op: fn(Register, Register) -> Instruction,
    ) -> Result<Register> {
        let (first, rest) = args
            .split_first()
            .ok_or_else(|| Error::Unsupported("empty arithmetic node".into()))?;
        let mut r = self.regs[first];
        for arg in rest {
            // Flattened symbolic nodes need not contain a shared prefix as
            // an Expr. Intern the resulting binary operations without moving
            // any operand or changing the parenthesization of the fold.
            let instr = op(r, self.regs[arg]);
            r = self.shared(instr)?;
        }
        Ok(r)
    }

    /// The register of `a` if `condition` is true, else of `b`.
    pub(crate) fn select(
        &mut self,
        condition: Register,
        a: Register,
        b: Register,
    ) -> Result<Register> {
        let choice = [condition, a, b];
        let k = match self.choices.get(&choice) {
            Some(&k) => k,
            None => {
                let k = index(self.program.choices.len())?;
                self.program.choices.push(choice);
                self.choices.insert(choice, k);
                k
            }
        };
        self.shared(Instruction::Select(k))
    }

    /// The register of an instruction, which may be there already.
    pub(crate) fn shared(&mut self, instr: Instruction) -> Result<Register> {
        if let Some(&reg) = self.arithmetic.get(&instr) {
            return Ok(reg);
        }
        let reg = self.emit(instr)?;
        self.arithmetic.insert(instr, reg);
        Ok(reg)
    }
}

// Estimate short expression prefixes without walking an unbounded tree.
// Put heavier terms first so cumulative expressions keep the most involved
// shared prefix, e.g. in a serial chain's joint-angle-dependent terms.
fn expression_weight(e: &Expr, depth: u8) -> usize {
    if depth == 0 {
        return 1;
    }
    1 + e
        .args()
        .iter()
        .take(8)
        .map(|arg| expression_weight(arg, depth - 1))
        .sum::<usize>()
}

fn small_integer(expr: &Expr) -> Option<i32> {
    expr.as_number()?.as_integer()?.to_i64()?.try_into().ok()
}

/// The sign of an exponent of `1/2` or `-1/2`.
fn half(e: &Expr) -> Option<i32> {
    let value = e.as_number()?.to_f64();
    (value.abs() == 0.5).then(|| value.signum() as i32)
}

fn unary(func: Func) -> Option<Unary> {
    Some(match func {
        Func::Sin => Unary::Sin,
        Func::Cos => Unary::Cos,
        Func::Tan => Unary::Tan,
        Func::Sinh => Unary::Sinh,
        Func::Cosh => Unary::Cosh,
        Func::Tanh => Unary::Tanh,
        Func::Exp => Unary::Exp,
        Func::Log => Unary::Log,
        Func::Log1p => Unary::Log1p,
        Func::Expm1 => Unary::Expm1,
        _ => return None,
    })
}
