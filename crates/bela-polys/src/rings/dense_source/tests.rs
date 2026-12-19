use super::*;
use crate::domain::Dom;
use crate::rings::{Gen, NamedGen};
use std::cell::RefCell;
#[derive(Clone)]
enum Node {
    List(Vec<Node>),
    Scalar(i64),
}
struct Host {
    calls: RefCell<Vec<i64>>,
    fail: bool,
}
impl DenseSourceHost for Host {
    type Value = Node;
    type Error = i64;
    fn length(&self, value: &Node) -> Result<usize, i64> {
        match value {
            Node::List(items) => Ok(items.len()),
            _ => Err(-1),
        }
    }
    fn item(&self, value: &Node, index: usize) -> Result<Node, i64> {
        match value {
            Node::List(items) => Ok(items[index].clone()),
            _ => Err(-1),
        }
    }
    fn truth(&self, value: &Node) -> Result<bool, i64> {
        let Node::Scalar(n) = value else {
            return Err(-1);
        };
        self.calls.borrow_mut().push(-*n);
        Ok(*n != 0)
    }
    fn coefficient(&self, value: &Node) -> Result<Coef, i64> {
        let Node::Scalar(n) = value else {
            return Err(-1);
        };
        self.calls.borrow_mut().push(*n);
        if self.fail {
            Err(*n)
        } else {
            Ok(Dom::ZZ.from_int(*n))
        }
    }
}
fn ring(names: &[&str]) -> Arc<PolyRing> {
    PolyRing::new(
        names
            .iter()
            .map(|name| Gen(Arc::new(NamedGen((*name).into()))))
            .collect(),
        Dom::ZZ,
    )
}
#[test]
fn dictionary_precedes_coercion_and_constant_failure_wins() {
    let h = Host {
        calls: RefCell::new(Vec::new()),
        fail: true,
    };
    let input = Node::List(vec![Node::Scalar(1), Node::Scalar(2), Node::Scalar(3)]);
    assert!(matches!(from_dense(&ring(&["x"]), &h, &input), Err(3)));
    assert_eq!(*h.calls.borrow(), vec![-3, -2, -1, 3]);
}
#[test]
fn multivariate_terms_skip_zeros_before_coercion() {
    let h = Host {
        calls: RefCell::new(Vec::new()),
        fail: false,
    };
    let r = ring(&["x", "y"]);
    let input = Node::List(vec![
        Node::List(vec![Node::Scalar(1), Node::Scalar(0)]),
        Node::List(vec![Node::Scalar(2), Node::Scalar(3)]),
    ]);
    let actual = from_dense(&r, &h, &input).unwrap();
    let expected = SPoly::from_terms(
        &r,
        [
            (vec![0, 0], Dom::ZZ.from_int(3)),
            (vec![0, 1], Dom::ZZ.from_int(2)),
            (vec![1, 1], Dom::ZZ.one()),
        ],
    );
    assert_eq!(actual, expected);
    assert_eq!(*h.calls.borrow(), vec![-3, -2, 0, -1, 3, 2, 1]);
}
