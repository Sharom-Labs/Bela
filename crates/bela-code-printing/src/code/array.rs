//! `ArrayPrinter` (`pycode.py`): the array expressions as `einsum`,
//! `transpose`, `add`, `ones` and `zeros` calls of the printer's module.
use super::Class;
use super::CodePrinter;
use super::PrintError;
use super::R;
use crate::expr::Expr;
use bela_tensor::array_expr::shape::{codegen_subranks, known_shape};
use bela_tensor::array_expr::{self as ae, ArrClass as A};

/// The class attributes `_module`, `_einsum`, `_add`, `_transpose`,
/// `_ones` and `_zeros` of the printer.
struct Attrs {
    module: &'static str,
    einsum: &'static str,
    add: &'static str,
    transpose: &'static str,
}

fn attrs(class: Class) -> Attrs {
    match class {
        Class::Tensorflow => Attrs {
            module: "tensorflow",
            einsum: "linalg.einsum",
            add: "math.add",
            transpose: "transpose",
        },
        Class::Torch => Attrs {
            module: "torch",
            einsum: "einsum",
            add: "add",
            transpose: "t",
        },
        c => Attrs {
            module: super::python::numpy::module(c),
            einsum: "einsum",
            add: "add",
            transpose: "transpose",
        },
    }
}

/// `self._module_format(self._module + "." + name)`.
fn func(p: &mut CodePrinter, name: &str) -> String {
    let m = attrs(p.class).module;
    p.module_format(&format!("{m}.{name}"))
}

/// The `_print_<name>` methods `ArrayPrinter` defines for array
/// expressions; None for the others.
pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> Option<R<String>> {
    if !bela_tensor::is_installed() {
        return None;
    }
    Some(match name {
        "ArrayTensorProduct" => tensor_product(p, e),
        "ArrayContraction" => contraction(p, e),
        "ArrayDiagonal" => diagonal(p, e),
        "PermuteDims" => (|| {
            let f = func(p, attrs(p.class).transpose);
            let inner = p.print(&e.args()[0])?;
            let af = ae::perm::af_of(&e.args()[1]).map_err(err)?;
            let af: Vec<String> = af.iter().map(|i| i.to_string()).collect();
            Ok(format!("{f}({inner}, [{}])", af.join(", ")))
        })(),
        "ArrayAdd" => {
            let a = attrs(p.class);
            fold(p, &format!("{}.{}", a.module, a.add), e.args())
        }
        // `_ones` and `_zeros` are `ones` and `zeros` in every printer.
        "OneArray" | "ZeroArray" => (|| {
            let f = func(p, if name == "OneArray" { "ones" } else { "zeros" });
            let dims = e.args().iter().map(|x| p.print(x)).collect::<R<Vec<_>>>()?;
            Ok(format!("{f}(({},))", dims.join(",")))
        })(),
        _ => return None,
    })
}

fn err(e: crate::error::Error) -> PrintError {
    PrintError::Value(e.to_string())
}

/// `_expand_fold_binary_op(op, args)`: `op(op(a, b), c)`.
fn fold(p: &mut CodePrinter, op: &str, args: &[Expr]) -> R<String> {
    if args.len() == 1 {
        return p.print(&args[0]);
    }
    let f = p.module_format(op);
    let inner = fold(p, op, &args[..args.len() - 1])?;
    let last = p.print(&args[args.len() - 1])?;
    Ok(format!("{f}({inner}, {last})"))
}

/// `_get_letter_generator_for_einsum`: `a`-`z`, then `A`-`Z`.
struct Letters(usize);

impl Letters {
    fn next(&mut self) -> R<char> {
        let i = self.0;
        self.0 += 1;
        match i {
            0..26 => Ok((b'a' + i as u8) as char),
            26..52 => Ok((b'A' + (i - 26) as u8) as char),
            _ => Err(PrintError::Value("out of letters".into())),
        }
    }
}

/// `_get_einsum_string(subranks, contraction_indices)`: the subscripts,
/// the free letters and the contracted letters.
fn einsum_string(subranks: &[usize], groups: &[Vec<usize>]) -> R<(String, Vec<char>, Vec<char>)> {
    let mut letters = Letters(0);
    // `d = {j: min(i) for i in contraction_indices for j in i}`: the last
    // group holding `j` wins.
    let d = |j: usize| -> Option<usize> {
        groups
            .iter()
            .rev()
            .find(|g| g.contains(&j))
            .and_then(|g| g.iter().min().copied())
    };
    let mut counter = 0;
    let mut mapping: Vec<(usize, char)> = Vec::new();
    let (mut s, mut free, mut dum) = (String::new(), Vec::new(), Vec::new());
    for &rank in subranks {
        for _ in 0..rank {
            let j = d(counter).unwrap_or(counter);
            counter += 1;
            let c = match mapping.iter().find(|(k, _)| *k == j) {
                Some(&(_, c)) => c,
                None => {
                    let c = letters.next()?;
                    mapping.push((j, c));
                    c
                }
            };
            s.push(c);
            if d(j).is_some() {
                if !dum.contains(&c) {
                    dum.push(c);
                }
            } else {
                free.push(c);
            }
        }
        s.push(',');
    }
    s.pop();
    Ok((s, free, dum))
}

/// `expr.subranks`.
fn subranks(e: &Expr) -> R<Vec<usize>> {
    Ok(codegen_subranks(e)
        .map_err(err)?
        .into_iter()
        .map(|r| r.max(0) as usize)
        .collect())
}

/// `_print_ArrayTensorProduct`.
fn tensor_product(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let mut letters = Letters(0);
    let mut parts = Vec::new();
    for r in subranks(e)? {
        let mut s = String::new();
        for _ in 0..r {
            s.push(letters.next()?);
        }
        parts.push(s);
    }
    let f = func(p, attrs(p.class).einsum);
    let args = p.print_args(e.args(), ", ")?;
    Ok(format!("{f}(\"{}\", {args})", parts.join(",")))
}

/// `_print_ArrayContraction`.
fn contraction(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let base = &e.args()[0];
    let groups = ae::groups(e).map_err(err)?;
    let product = ae::is(base, A::ArrayTensorProduct);
    let ranks = if product {
        subranks(base)?
    } else {
        vec![known_shape(base).map_err(err)?.len()]
    };
    let (s, mut free, _) = einsum_string(&ranks, &groups)?;
    if groups.is_empty() {
        return p.print(base);
    }
    let elems = if product {
        p.print_args(base.args(), ",")?
    } else {
        p.print(base)?
    };
    free.sort();
    let f = func(p, attrs(p.class).einsum);
    let free: String = free.into_iter().collect();
    Ok(format!("{f}(\"{s}->{free}\", {elems})"))
}

/// `_print_ArrayDiagonal`.
fn diagonal(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let groups = ae::groups(e).map_err(err)?;
    let inner = &e.args()[0];
    let (ranks, elems) = if ae::is(inner, A::ArrayTensorProduct) {
        (subranks(inner)?, inner.args().to_vec())
    } else {
        (subranks(e)?, vec![inner.clone()])
    };
    let (s, free, dum) = einsum_string(&ranks, &groups)?;
    let elems = p.print_args(&elems, ", ")?;
    let f = func(p, attrs(p.class).einsum);
    let out: String = free.into_iter().chain(dum).collect();
    Ok(format!("{f}(\"{s}->{out}\", {elems})"))
}

/// `ArrayPrinter._arrayify` is available after tensor has installed its node families.
pub(super) fn arrayify(e: &Expr) -> Option<Expr> {
    if !bela_tensor::is_installed() {
        return None;
    }
    ae::from_indexed::convert_indexed_to_array(e, None).ok()
}
