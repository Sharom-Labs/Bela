use super::*;
#[test]
fn source_division_failure_retains_raw_polynomial_representations() {
    assert_eq!(
        division_failure_message("[False, 2]", "[MPQ(1,1)]", &Dom::QQ),
        "couldn't reduce degree in a polynomial division algorithm when dividing [False, 2] by [MPQ(1,1)]. This can happen when it's not possible to detect zero in the coefficient domain. The domain of computation is QQ. Zero detection is guaranteed in this coefficient domain. This may indicate a bug in SymPy or the domain is user defined and doesn't implement zero detection properly."
    );
}
#[derive(Clone)]
enum Node {
    Int(i32),
    List(Vec<Node>),
}
struct Host;
impl TreeHost for Host {
    type Value = Node;
    type Error = &'static str;
    fn tree_length(&self, v: &Node) -> Result<usize, Self::Error> {
        if let Node::List(xs) = v {
            Ok(xs.len())
        } else {
            Err("scalar length")
        }
    }
    fn tree_item(&self, v: &Node, i: usize) -> Result<Node, Self::Error> {
        if let Node::List(xs) = v {
            xs.get(i).cloned().ok_or("index")
        } else {
            Err("scalar item")
        }
    }
    fn tree_truth(&self, v: &Node) -> Result<bool, Self::Error> {
        Ok(match v {
            Node::Int(n) => *n != 0,
            Node::List(xs) => !xs.is_empty(),
        })
    }
}
#[test]
fn dictionary_traverses_the_second_coefficient_first() {
    let f = Node::List(vec![Node::List(vec![Node::Int(1)]), Node::Int(2)]);
    assert_eq!(dictionary_walk(&Host, &f, 1), Err("scalar length"));
}
#[test]
fn negative_levels_do_not_stop_the_source_descent_at_zero() {
    let f = Node::List(vec![Node::Int(1)]);
    assert_eq!(zero_p(&Host, &f, -1), Err("scalar length"));
    assert_eq!(dictionary_walk(&Host, &f, -1), Err("scalar length"));
    assert!(!zero_p(&Host, &f, 0).unwrap());
}
#[test]
fn missing_levels_are_not_padded() {
    let f = Node::List(vec![Node::Int(1), Node::Int(2)]);
    assert_eq!(dictionary_walk(&Host, &f, 1), Err("scalar length"));
    assert!(dictionary_walk(&Host, &f, 0).is_ok());
}
#[test]
fn empty_typed_content_has_no_slice_panic() {
    for level in [1, 2, 3] {
        assert!(crate::euclidtools::dmp_content(&Dmp::N(vec![]), level, &Dom::ZZ).is_ok());
    }
}
#[test]
fn zero_tests_keep_the_source_depth() {
    let f = Node::List(vec![Node::List(vec![])]);
    assert!(zero_p(&Host, &f, 1).unwrap());
    assert!(!zero_p(&Host, &f, 2).unwrap());
    assert!(dictionary_walk(&Host, &f, 2).is_ok());
}
