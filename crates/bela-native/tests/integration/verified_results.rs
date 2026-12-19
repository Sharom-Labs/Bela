use bela_core::Context;
use bela_native::{Ctx, NativeHost, Value, bind, find};
use bela_parsing::sympy::parse_expr;

fn field<'a>(value: &'a Value, key: &str) -> &'a Value {
    let Value::Dict(fields) = value else {
        panic!("expected dictionary")
    };
    fields
        .iter()
        .find_map(|(k, v)| match k {
            Value::Str(k) if k.as_ref() == key => Some(v),
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn invoke(c: &Ctx<'_>, name: &str, args: &[&str]) -> Value {
    let op = find(name).unwrap_or_else(|| panic!("unregistered {name}"));
    let values = args
        .iter()
        .map(|src| Value::Expr(parse_expr(c.core, src).unwrap()))
        .collect();
    op.run(c, &bind::<&str>(op, values, vec![]).unwrap())
        .unwrap()
}

const KINDS: [&str; 4] = [
    "proven-by-exact-check",
    "certified-at-points",
    "refuted",
    "unknown",
];

pub(super) fn verified_corpus() {
    bela_engine::install_all();
    let c = Ctx::new(Context::global(), &NativeHost);
    let factors = [
        "x**2-1",
        "x**3-1",
        "x**4+4",
        "x**2+2*x*y+y**2",
        "3*x**2/2-3/2",
        "x**4-2*x**2+1",
        "x**2+1",
        "(x**2-1)/(x+2)",
    ];
    let integrands = [
        "1",
        "x",
        "x**2+2*x+3",
        "(x+1)**3",
        "sin(3*x)",
        "cos(x)",
        "exp(2*x)",
        "x*exp(x)",
        "1/x",
        "exp(-x**2)",
        "sin(x**x)",
    ];
    for (name, inputs) in [
        ("factor", factors.as_slice()),
        ("integrate", integrands.as_slice()),
    ] {
        let mut counts = [0; 4];
        for input in inputs {
            let args = if name == "factor" {
                vec![*input]
            } else {
                vec![*input, "x"]
            };
            let plain = invoke(&c, name, &args);
            let checked = invoke(&c, &format!("ext.verified.{name}"), &args);
            let Value::Expr(a) = plain else {
                panic!("expected plain expression for {input}")
            };
            let Value::Expr(b) = field(&checked, "result") else {
                panic!("expected wrapped expression")
            };
            assert_eq!(&a, b, "changed result for {input}");
            let Value::Str(kind) = field(field(&checked, "verdict"), "kind") else {
                panic!("expected verdict kind")
            };
            counts[KINDS.iter().position(|&k| k == kind.as_ref()).unwrap()] += 1;
        }
        println!("{name}: {counts:?} ({KINDS:?})");
        assert!(counts[0] >= 3 && counts[1] > 0);
        assert_eq!(counts[2], 0);
        if name == "integrate" {
            assert!(counts[3] > 0);
        }
    }
}
