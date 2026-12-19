// `DFM` (SymPy's FLINT dense format) through the native host: the same
// kernels the Python host runs, over the engine's exact dense matrices.
use crate::{Ctx, NativeHost, Result, Value, ValueExt as _, bind, find};
use bela_core::Context;
use bela_polys::domain::Dom;

fn core() -> &'static Context {
    bela_engine::install_all();
    Context::global()
}

fn invoke(name: &str, args: Vec<Value>) -> Result<Value> {
    let op = find(name).unwrap();
    op.run(&Ctx::new(core(), &NativeHost), &bind::<&str>(op, args, [])?)
}

fn run(name: &str, args: Vec<Value>) -> Value {
    invoke(name, args).unwrap()
}

fn cls() -> Value {
    Value::ClassIdentity(bela_native_polys::ops::polys_dfm::CLASS.identity())
}

fn zz() -> Value {
    Value::Domain(Dom::ZZ)
}

fn qq() -> Value {
    Value::Domain(Dom::QQ)
}

fn ints(xs: &[i64]) -> Value {
    Value::List(xs.iter().copied().map(Value::int).collect())
}

fn rows(input: &[&[i64]]) -> Value {
    Value::List(input.iter().map(|r| ints(r)).collect())
}

fn pair(r: i64, c: i64) -> Value {
    Value::Tuple(vec![Value::int(r), Value::int(c)])
}

fn over(input: &[&[i64]], k: Value) -> Value {
    let (r, c) = (input.len() as i64, input.first().map_or(0, |x| x.len()) as i64);
    run("DFM.from_list", vec![cls(), rows(input), pair(r, c), k])
}

fn dfm(input: &[&[i64]]) -> Value {
    over(input, zz())
}

fn text(v: &Value) -> String {
    format!("{v:?}")
}

fn truth(v: Value) -> bool {
    match v {
        Value::Bool(b) => b,
        other => panic!("expected a bool, got {other:?}"),
    }
}

/// `a == b` as `DFM.__eq__` decides it.
fn same(a: &Value, b: &Value) -> bool {
    truth(run("DFM.__eq__", vec![a.clone(), b.clone()]))
}

fn assert_rows(v: &Value, expected: &[&[i64]]) {
    assert_eq!(text(&run("DFM.to_list", vec![v.clone()])), text(&rows(expected)));
}

fn assert_int(v: Value, n: i64) {
    assert_eq!(text(&v), text(&Value::int(n)));
}

fn example() -> Value {
    dfm(&[&[1, 2], &[3, 4]])
}

#[test]
fn test_dfm_init() {
    let a = run("DFM.from_list", vec![cls(), rows(&[&[1, 2]]), pair(1, 2), zz()]);
    assert_rows(&a, &[&[1, 2]]);
    assert!(invoke("DFM.from_list", vec![cls(), rows(&[&[1, 2]]), pair(2, 2), zz()]).is_err());
}

#[test]
fn test_dfm_supports_domain() {
    assert!(truth(run("DFM._supports_domain", vec![cls(), zz()])));
    assert!(truth(run("DFM._supports_domain", vec![cls(), qq()])));
    // The native host has no FLINT ground types: prime fields stay unsupported.
    let gf = Value::Domain(Dom::FF(std::sync::Arc::new(bela_polys::ff::FFDom::new(
        5.into(),
        true,
    ))));
    assert!(!truth(run("DFM._supports_domain", vec![cls(), gf])));
}

#[test]
fn test_dfm_get_flint_func() {
    // python-flint is a Python library: there is no FLINT matrix class here.
    assert!(invoke("DFM._get_flint_func", vec![cls(), zz()]).is_err());
}

#[test]
fn test_dfm_str() {
    assert_eq!(text(&run("DFM.__str__", vec![example()])), text(&Value::str("[[1, 2], [3, 4]]")));
}

#[test]
fn test_dfm_repr() {
    assert_eq!(
        text(&run("DFM.__repr__", vec![example()])),
        text(&Value::str("DFM([[1, 2], [3, 4]], (2, 2), ZZ)"))
    );
}

#[test]
fn test_dfm_eq() {
    assert!(same(&example(), &example()));
    assert!(!same(&example(), &dfm(&[&[1, 2], &[3, 5]])));
    assert!(!same(&example(), &over(&[&[1, 2], &[3, 4]], qq())));
}

#[test]
fn test_dfm_ne() {
    assert!(truth(run("DFM.__ne__", vec![example(), dfm(&[&[0, 2], &[3, 4]])])));
    assert!(!truth(run("DFM.__ne__", vec![example(), example()])));
}

#[test]
fn test_dfm_getitem_dunder() {
    let key = Value::Tuple(vec![Value::int(1), Value::int(0)]);
    assert_int(run("DFM.__getitem__", vec![example(), key]), 3);
    let out = Value::Tuple(vec![Value::int(2), Value::int(0)]);
    assert!(invoke("DFM.__getitem__", vec![example(), out]).is_err());
}

#[test]
fn test_dfm_from_list() {
    assert_rows(&dfm(&[&[5], &[6]]), &[&[5], &[6]]);
}

#[test]
fn test_dfm_to_list() {
    assert_rows(&example(), &[&[1, 2], &[3, 4]]);
}

#[test]
fn test_dfm_copy() {
    let a = example();
    let b = run("DFM.copy", vec![a.clone()]);
    run("DFM.setitem", vec![b.clone(), Value::int(0), Value::int(0), Value::int(9)]);
    assert_rows(&a, &[&[1, 2], &[3, 4]]);
    assert_rows(&b, &[&[9, 2], &[3, 4]]);
}

#[test]
fn test_dfm_to_ddm() {
    let d = run("DFM.to_ddm", vec![example()]);
    assert_eq!(text(&run("DDM.to_list", vec![d])), text(&rows(&[&[1, 2], &[3, 4]])));
}

#[test]
fn test_dfm_to_sdm() {
    let s = run("DFM.to_sdm", vec![dfm(&[&[1, 0], &[0, 4]])]);
    assert_int(run("SDM.nnz", vec![s]), 2);
}

#[test]
fn test_dfm_to_dfm() {
    assert!(same(&run("DFM.to_dfm", vec![example()]), &example()));
}

#[test]
fn test_dfm_to_dfm_or_ddm() {
    assert!(same(&run("DFM.to_dfm_or_ddm", vec![example()]), &example()));
}

#[test]
fn test_dfm_from_ddm() {
    let d = run("DFM.to_ddm", vec![example()]);
    assert!(same(&run("DFM.from_ddm", vec![cls(), d]), &example()));
}

#[test]
fn test_dfm_from_list_flat() {
    let a = run("DFM.from_list_flat", vec![cls(), ints(&[1, 2, 3, 4]), pair(2, 2), zz()]);
    assert!(same(&a, &example()));
    assert!(invoke("DFM.from_list_flat", vec![cls(), ints(&[1, 2, 3]), pair(2, 2), zz()]).is_err());
}

#[test]
fn test_dfm_to_list_flat() {
    assert_eq!(text(&run("DFM.to_list_flat", vec![example()])), text(&ints(&[1, 2, 3, 4])));
}

#[test]
fn test_dfm_to_flat_nz() {
    let a = dfm(&[&[0, 2], &[3, 0]]);
    let Value::Tuple(parts) = run("DFM.to_flat_nz", vec![a.clone()]) else {
        panic!("expected (elements, data)");
    };
    let back = run("DFM.from_flat_nz", vec![cls(), parts[0].clone(), parts[1].clone(), zz()]);
    assert!(same(&back, &a));
}

#[test]
fn test_dfm_from_flat_nz() {
    let a = dfm(&[&[5, 0], &[0, 7]]);
    let Value::Tuple(parts) = run("DFM.to_flat_nz", vec![a.clone()]) else {
        panic!("expected (elements, data)");
    };
    let back = run("DFM.from_flat_nz", vec![cls(), parts[0].clone(), parts[1].clone(), zz()]);
    assert_rows(&back, &[&[5, 0], &[0, 7]]);
}

#[test]
fn test_dfm_to_dod() {
    let a = dfm(&[&[1, 0], &[0, 4]]);
    let dod = run("DFM.to_dod", vec![a.clone()]);
    assert!(same(&run("DFM.from_dod", vec![cls(), dod, pair(2, 2), zz()]), &a));
}

#[test]
fn test_dfm_from_dod() {
    let dod = Value::Dict(vec![(Value::int(0), Value::Dict(vec![(Value::int(1), Value::int(2))]))]);
    let a = run("DFM.from_dod", vec![cls(), dod, pair(2, 2), zz()]);
    assert_rows(&a, &[&[0, 2], &[0, 0]]);
}

#[test]
fn test_dfm_to_dok() {
    let a = dfm(&[&[1, 0], &[0, 4]]);
    let dok = run("DFM.to_dok", vec![a.clone()]);
    assert!(same(&run("DFM.from_dok", vec![cls(), dok, pair(2, 2), zz()]), &a));
}

#[test]
fn test_dfm_from_dok() {
    let dok = Value::Dict(vec![(pair(1, 0), Value::int(3))]);
    let a = run("DFM.from_dok", vec![cls(), dok, pair(2, 2), zz()]);
    assert_rows(&a, &[&[0, 0], &[3, 0]]);
}

#[test]
fn test_dfm_iter_values() {
    let values = run("DFM.iter_values", vec![dfm(&[&[1, 0], &[0, 4]])]);
    let got = bela_native_base::object::iter::items(&Ctx::new(core(), &NativeHost), &values);
    assert_eq!(text(&Value::List(got.unwrap())), text(&ints(&[1, 4])));
}

#[test]
fn test_dfm_iter_items() {
    let items = run("DFM.iter_items", vec![dfm(&[&[0, 0], &[0, 4]])]);
    let got = bela_native_base::object::iter::items(&Ctx::new(core(), &NativeHost), &items).unwrap();
    assert_eq!(text(&Value::List(got)), text(&Value::List(vec![Value::Tuple(vec![pair(1, 1), Value::int(4)])])));
}

#[test]
fn test_dfm_convert_to() {
    let q = run("DFM.convert_to", vec![example(), qq()]);
    assert!(same(&q, &over(&[&[1, 2], &[3, 4]], qq())));
    assert!(invoke("DFM.convert_to", vec![example(), Value::Domain(Dom::ZZ_I)]).is_err());
}

#[test]
fn test_dfm_getitem() {
    assert_int(run("DFM.getitem", vec![example(), Value::int(1), Value::int(0)]), 3);
    assert_int(run("DFM.getitem", vec![example(), Value::int(-1), Value::int(-1)]), 4);
    assert!(invoke("DFM.getitem", vec![example(), Value::int(2), Value::int(0)]).is_err());
}

#[test]
fn test_dfm_setitem() {
    let a = example();
    run("DFM.setitem", vec![a.clone(), Value::int(1), Value::int(1), Value::int(0)]);
    assert_rows(&a, &[&[1, 2], &[3, 0]]);
    assert!(invoke("DFM.setitem", vec![a, Value::int(0), Value::int(5), Value::int(1)]).is_err());
}

#[test]
fn test_dfm_extract() {
    let a = dfm(&[&[1, 2, 3], &[4, 5, 6]]);
    let e = run("DFM.extract", vec![a, ints(&[1]), ints(&[0, 2])]);
    assert_rows(&e, &[&[4, 6]]);
}

#[test]
fn test_dfm_extract_slice() {
    // Python slices are host objects; the native host has none to pass.
    let a = dfm(&[&[1, 2, 3], &[4, 5, 6]]);
    assert!(invoke("DFM.extract_slice", vec![a, Value::None, Value::None]).is_err());
}

#[test]
fn test_dfm_neg() {
    assert_rows(&run("DFM.neg", vec![dfm(&[&[1, -2]])]), &[&[-1, 2]]);
}

#[test]
fn test_dfm_dunder_neg() {
    assert_rows(&run("DFM.__neg__", vec![dfm(&[&[1, -2]])]), &[&[-1, 2]]);
}

#[test]
fn test_dfm_add() {
    assert_rows(&run("DFM.add", vec![dfm(&[&[1, 2]]), dfm(&[&[3, 4]])]), &[&[4, 6]]);
}

#[test]
fn test_dfm_sub() {
    assert_rows(&run("DFM.sub", vec![dfm(&[&[1, 2]]), dfm(&[&[3, 5]])]), &[&[-2, -3]]);
}

#[test]
fn test_dfm_mul() {
    assert_rows(&run("DFM.mul", vec![dfm(&[&[1, 2]]), Value::int(3)]), &[&[3, 6]]);
}

#[test]
fn test_dfm_rmul() {
    assert_rows(&run("DFM.rmul", vec![dfm(&[&[1, 2]]), Value::int(3)]), &[&[3, 6]]);
}

#[test]
fn test_dfm_mul_elementwise() {
    let p = run("DFM.mul_elementwise", vec![dfm(&[&[1, 2]]), dfm(&[&[3, 4]])]);
    assert_rows(&p, &[&[3, 8]]);
}

#[test]
fn test_dfm_matmul() {
    assert_rows(&run("DFM.matmul", vec![example(), example()]), &[&[7, 10], &[15, 22]]);
    assert!(invoke("DFM.matmul", vec![dfm(&[&[1, 2]]), dfm(&[&[1, 2]])]).is_err());
}

#[test]
fn test_dfm_zeros() {
    assert_rows(&run("DFM.zeros", vec![cls(), pair(2, 1), zz()]), &[&[0], &[0]]);
}

#[test]
fn test_dfm_ones() {
    assert_rows(&run("DFM.ones", vec![cls(), pair(1, 2), zz()]), &[&[1, 1]]);
}

#[test]
fn test_dfm_eye() {
    assert_rows(&run("DFM.eye", vec![cls(), Value::int(2), zz()]), &[&[1, 0], &[0, 1]]);
}

#[test]
fn test_dfm_diag() {
    assert_rows(&run("DFM.diag", vec![cls(), ints(&[2, 3]), zz()]), &[&[2, 0], &[0, 3]]);
}

#[test]
fn test_dfm_applyfunc() {
    // Applying a function needs a callable; the native host has no closures.
    assert!(invoke("DFM.applyfunc", vec![example(), Value::None, zz()]).is_err());
}

#[test]
fn test_dfm_transpose() {
    assert_rows(&run("DFM.transpose", vec![dfm(&[&[1, 2, 3]])]), &[&[1], &[2], &[3]]);
}

#[test]
fn test_dfm_hstack() {
    let h = run("DFM.hstack", vec![dfm(&[&[1]]), dfm(&[&[2]]), dfm(&[&[3]])]);
    assert_rows(&h, &[&[1, 2, 3]]);
}

#[test]
fn test_dfm_vstack() {
    let v = run("DFM.vstack", vec![dfm(&[&[1, 2]]), dfm(&[&[3, 4]])]);
    assert_rows(&v, &[&[1, 2], &[3, 4]]);
}

#[test]
fn test_dfm_diagonal() {
    assert_eq!(text(&run("DFM.diagonal", vec![example()])), text(&ints(&[1, 4])));
}

#[test]
fn test_dfm_is_upper() {
    assert!(truth(run("DFM.is_upper", vec![dfm(&[&[1, 2], &[0, 4]])])));
    assert!(!truth(run("DFM.is_upper", vec![example()])));
}

#[test]
fn test_dfm_is_lower() {
    assert!(truth(run("DFM.is_lower", vec![dfm(&[&[1, 0], &[3, 4]])])));
    assert!(!truth(run("DFM.is_lower", vec![example()])));
}

#[test]
fn test_dfm_is_diagonal() {
    assert!(truth(run("DFM.is_diagonal", vec![dfm(&[&[1, 0], &[0, 4]])])));
    assert!(!truth(run("DFM.is_diagonal", vec![example()])));
}

#[test]
fn test_dfm_is_zero_matrix() {
    assert!(truth(run("DFM.is_zero_matrix", vec![dfm(&[&[0, 0]])])));
    assert!(!truth(run("DFM.is_zero_matrix", vec![dfm(&[&[0, 1]])])));
}

#[test]
fn test_dfm_nnz() {
    assert_int(run("DFM.nnz", vec![dfm(&[&[0, 2], &[3, 0]])]), 2);
}

#[test]
fn test_dfm_scc() {
    let one = run("DFM.scc", vec![dfm(&[&[1, 1], &[1, 1]])]);
    assert_eq!(text(&one), text(&Value::List(vec![ints(&[0, 1])])));
}

#[test]
fn test_dfm_det() {
    assert_int(run("DFM.det", vec![example()]), -2);
    assert!(invoke("DFM.det", vec![dfm(&[&[1, 2]])]).is_err());
}

#[test]
fn test_dfm_charpoly() {
    assert_eq!(text(&run("DFM.charpoly", vec![example()])), text(&ints(&[1, -5, -2])));
}

#[test]
fn test_dfm_inv() {
    let a = over(&[&[2, 0], &[0, 1]], qq());
    let inv = run("DFM.inv", vec![a.clone()]);
    let eye = run("DFM.eye", vec![cls(), Value::int(2), qq()]);
    assert!(same(&run("DFM.matmul", vec![inv, a]), &eye));
    // Not over a field, not square, and singular.
    assert!(invoke("DFM.inv", vec![example()]).is_err());
    assert!(invoke("DFM.inv", vec![over(&[&[1, 2]], qq())]).is_err());
    assert!(invoke("DFM.inv", vec![over(&[&[1, 2], &[2, 4]], qq())]).is_err());
}

#[test]
fn test_dfm_lu() {
    let a = over(&[&[1, 2], &[3, 4]], qq());
    let Value::Tuple(parts) = run("DFM.lu", vec![a.clone()]) else {
        panic!("expected (L, U, swaps)");
    };
    assert!(same(&run("DFM.matmul", vec![parts[0].clone(), parts[1].clone()]), &a));
}

#[test]
fn test_dfm_qr() {
    let a = over(&[&[1, 0], &[0, 2]], qq());
    let Value::Tuple(parts) = run("DFM.qr", vec![a.clone()]) else {
        panic!("expected (Q, R)");
    };
    assert!(same(&run("DFM.matmul", vec![parts[0].clone(), parts[1].clone()]), &a));
}

#[test]
fn test_dfm_lu_solve() {
    let a = over(&[&[1, 2], &[3, 4]], qq());
    let b = over(&[&[5], &[6]], qq());
    let x = run("DFM.lu_solve", vec![a.clone(), b.clone()]);
    assert!(same(&run("DFM.matmul", vec![a, x]), &b));
    let singular = over(&[&[1, 2], &[2, 4]], qq());
    assert!(invoke("DFM.lu_solve", vec![singular, b]).is_err());
}

#[test]
fn test_dfm_fflu() {
    let Value::Tuple(parts) = run("DFM.fflu", vec![example()]) else {
        panic!("expected (P, L, D, U)");
    };
    assert_rows(&parts[3], &[&[1, 2], &[0, -2]]);
    assert!(truth(run("DFM.is_lower", vec![parts[1].clone()])));
}

#[test]
fn test_dfm_nullspace() {
    let a = over(&[&[1, 1], &[1, 1]], qq());
    let out = run("DFM.nullspace", vec![a.clone()]);
    let basis = match out {
        Value::Tuple(parts) => parts[0].clone(),
        basis => basis,
    };
    let t = run("DFM.transpose", vec![basis]);
    assert!(truth(run("DFM.is_zero_matrix", vec![run("DFM.matmul", vec![a, t])])));
}

#[test]
fn test_dfm_nullspace_from_rref() {
    let r = over(&[&[1, 1]], qq());
    let Value::Tuple(parts) = run("DFM.nullspace_from_rref", vec![r, ints(&[0])]) else {
        panic!("expected (nullspace, nonpivots)");
    };
    assert!(same(&parts[0], &over(&[&[-1, 1]], qq())));
}

#[test]
fn test_dfm_particular() {
    let a = over(&[&[1, 0, 2], &[0, 1, 3]], qq());
    assert!(same(&run("DFM.particular", vec![a]), &over(&[&[2, 3]], qq())));
}

#[test]
fn test_dfm_lll() {
    let a = dfm(&[&[1, 0, 0], &[0, 1, 0], &[100, 100, 1]]);
    let b = run("DFM.lll", vec![a]);
    // A unimodular lattice reduces to unit vectors.
    let det = run("DFM.det", vec![b.clone()]);
    assert!(text(&det) == text(&Value::int(1)) || text(&det) == text(&Value::int(-1)));
    assert_int(run("DFM.nnz", vec![b]), 3);
    assert!(invoke("DFM.lll", vec![dfm(&[&[1, 2], &[2, 4]])]).is_err());
    assert!(invoke("DFM.lll", vec![over(&[&[1, 0]], qq())]).is_err());
}

#[test]
fn test_dfm_lll_transform() {
    let a = dfm(&[&[1, 0, 0], &[0, 1, 0], &[100, 100, 1]]);
    let Value::Tuple(parts) = run("DFM.lll_transform", vec![a.clone()]) else {
        panic!("expected (basis, transform)");
    };
    assert!(same(&run("DFM.matmul", vec![parts[1].clone(), a]), &parts[0]));
}
