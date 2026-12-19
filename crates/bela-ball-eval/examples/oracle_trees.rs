//! Test-only postfix tree bridge; never uses the SymPy-dialect evalf/N path.
use std::io::{self, BufRead};
use bela_ball_eval::{Int, Options, certify};
use bela_core::{Context, Expr, Func, Node, Number, Special};
fn parse(c: &Context, tokens: &[&str]) -> Expr {
    let mut stack = Vec::new();
    for token in tokens {
        let node = match *token {
            "pi" => c.special(Special::Pi),
            "E" => c.special(Special::E),
            "add" | "mul" | "pow" | "sub" | "div" => {
                let b = stack.pop().expect("right operand");
                let a = stack.pop().expect("left operand");
                match *token {
                    "add" => c.intern(Node::Add(vec![a, b].into_boxed_slice())),
                    "mul" => c.intern(Node::Mul(vec![a, b].into_boxed_slice())),
                    "pow" => c.intern(Node::Pow([a, b])),
                    "sub" => c.intern(Node::Add(
                        vec![
                            a,
                            c.intern(Node::Mul(vec![c.integer(-1), b].into_boxed_slice())),
                        ]
                        .into_boxed_slice(),
                    )),
                    _ => c.intern(Node::Mul(
                        vec![a, c.intern(Node::Pow([b, c.integer(-1)]))].into_boxed_slice(),
                    )),
                }
            }
            "sqrt" => {
                let a = stack.pop().expect("sqrt operand");
                let half = c.intern(Node::Number(Number::rational(1.into(), 2.into()).unwrap()));
                c.intern(Node::Pow([a, half]))
            }
            "exp" | "log" | "sin" | "cos" | "atan" => {
                let a = stack.pop().expect("function operand");
                let f = match *token {
                    "exp" => Func::Exp,
                    "log" => Func::Log,
                    "sin" => Func::Sin,
                    "cos" => Func::Cos,
                    _ => Func::Atan,
                };
                c.intern(Node::Func(f, vec![a].into_boxed_slice()))
            }
            _ if token.starts_with("q:") => {
                let parts: Vec<_> = token.split(':').collect();
                let n: Int = parts[1].parse().unwrap();
                let d: Int = parts[2].parse().unwrap();
                c.intern(Node::Number(Number::rational(n.into(), d.into()).unwrap()))
            }
            _ => c.intern(Node::Number(Number::Integer(
                token.parse::<Int>().unwrap().into(),
            ))),
        };
        stack.push(node);
    }
    assert_eq!(stack.len(), 1, "postfix tree");
    stack.pop().unwrap()
}
fn main() {
    let c = Context::new();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split_whitespace().collect();
        let options = Options {
            digits: fields[0].parse().unwrap(),
            max_bits: fields[1].parse().unwrap(),
        };
        let expression = parse(&c, &fields[2..]);
        let result = certify(&expression, options).unwrap();
        let mut fields = vec![
            if result.certified() {
                "certified".to_owned()
            } else {
                "cannot_certify".to_owned()
            },
            result.working_bits.to_string(),
            result.attempts.to_string(),
            result.sign.name().to_owned(),
        ];
        if let Some(d) = result.decimal {
            fields.extend([d.significand.to_string(), d.exponent.to_string()]);
        } else {
            fields.extend(["-".to_owned(), "-".to_owned()]);
        }
        if let Some(b) = result.ball {
            let (l, u) = b.bounds().unwrap();
            fields.extend([
                l.coefficient().to_string(),
                l.exponent().to_string(),
                u.coefficient().to_string(),
                u.exponent().to_string(),
            ]);
        } else {
            fields.extend(vec!["-".to_owned(); 4]);
        }
        fields.push(result.failure.map_or("none".to_owned(), |e| e.to_string()));
        println!("{}", fields.join("|"));
    }
}
