use super::*;

fn all_taocp(m: &[i64]) -> Vec<Vec<Vec<(usize, i64)>>> {
    let mut t = Taocp::new(m);
    let mut out = vec![];
    while t.advance() {
        out.push(state_parts(&t.f, t.lpart, &t.pstack));
    }
    out
}

#[test]
fn taocp_matches_sympy() {
    // list_visitor over multiset_partitions_taocp([2, 1]) with 'ab':
    // [['a','a','b']], [['a','a'],['b']], [['a','b'],['a']],
    // [['a'],['a'],['b']]
    assert_eq!(
        all_taocp(&[2, 1]),
        vec![
            vec![vec![(0, 2), (1, 1)]],
            vec![vec![(0, 2)], vec![(1, 1)]],
            vec![vec![(0, 1), (1, 1)], vec![(0, 1)]],
            vec![vec![(0, 1)], vec![(0, 1)], vec![(1, 1)]],
        ]
    );
    assert_eq!(all_taocp(&[2, 2]).len(), 9);
}

#[test]
fn traverser_counts() {
    let mut t = Traverser::new();
    assert_eq!(t.count_partitions(&[2, 2]), 9);
    assert_eq!(t.count_partitions_slow(&[3, 2, 1]), 52);
    let mut e = Enumeration::new(Traverser::new(), Enum::Range { lb: 1, ub: 2 }, &[2, 2]);
    let mut n = 0;
    while e.advance() {
        assert_eq!(e.t.lpart, 1);
        n += 1;
    }
    assert_eq!(n, 4);
}
