use std::collections::HashMap;
use bela_core::diff::diff_many;
use bela_core::hash::ExprMap;
use bela_core::{Error, Func, Node, Result};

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

struct Compiler {
    reorder: bool,
    program: Program,
    anchor: Option<Expr>,
    regs: ExprMap<Register>,
    stack: Vec<(Expr, bool)>,
    arithmetic: HashMap<Instruction, Register>,
}

impl Compiler {
    fn new(inputs: &[Expr]) -> Result<Self> {
        Ok(Self {
            reorder: false,
            regs: input_registers(inputs)?,
            program: Program {
                inputs: inputs.len(),
                code: Vec::new(),
                literals: Vec::new(),
                machine_literals: Vec::new(),
                outputs: Vec::new(),
                requires_complex: false,
                batch: Default::default(),
            },
            anchor: inputs.first().cloned(),
            stack: Vec::new(),
            arithmetic: HashMap::new(),
        })
    }

    fn finish(mut self) -> Program {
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
        if !value.is_finite() {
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

    fn lower_node(&mut self, expr: &Expr) -> Result<Register> {
        match expr.node() {
            Node::Number(n) => {
                self.literal(Literal::Number(n.clone()), Complex64::new(n.to_f64(), 0.0))
            }
            Node::Special(s) => {
                let value = match s {
                    Special::ImaginaryUnit => Complex64::i(),
                    Special::Pi => std::f64::consts::PI.into(),
                    Special::E => std::f64::consts::E.into(),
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
            Node::Pow([b, e]) => self.emit(match small_integer(e) {
                Some(n) => Instruction::PowI(self.regs[b], n),
                None => Instruction::Pow(self.regs[b], self.regs[e]),
            }),
            Node::Func(f, args) => {
                self.emit(Instruction::Unary(unary(*f).unwrap(), self.regs[&args[0]]))
            }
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
            r = if let Some(&reg) = self.arithmetic.get(&instr) {
                reg
            } else {
                let reg = self.emit(instr)?;
                self.arithmetic.insert(instr, reg);
                reg
            };
        }
        Ok(r)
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
