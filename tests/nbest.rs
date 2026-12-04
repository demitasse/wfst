use std::io::Cursor;

use wfst::algorithms::shortestpath::shortest_paths;
use wfst::semiring::Weight;
use wfst::semiring::floatweight::TropicalWeight;
use wfst::wfst_vec::VecFst;
use wfst::{Arc, Fst, StateId};

type TestWeight = TropicalWeight<f32>;
type TestFst = VecFst<TestWeight>;
type Path = (Vec<(usize, usize)>, TestWeight);

fn load_fst(input: &str) -> TestFst {
    wfst::wfst_io::from_fsm_format::<f32, TestWeight, TestFst, _>(
        TestFst::new(),
        Cursor::new(input),
        None,
        None,
    )
    .expect("parse FSM fixture")
}

fn collect_paths(fst: &TestFst) -> Vec<Path> {
    fn visit(
        fst: &TestFst,
        state: StateId,
        labels: &mut Vec<(usize, usize)>,
        weight: &TestWeight,
        paths: &mut Vec<Path>,
    ) {
        for arc in fst.arc_iter(state).expect("valid state") {
            let next_state = arc.nextstate();
            let ilabel = arc.ilabel();
            let olabel = arc.olabel();
            let next_weight = weight.times(&arc.weight());

            if ilabel != 0 || olabel != 0 {
                labels.push((ilabel, olabel));
            }

            if fst.is_final(next_state).expect("valid transition target") {
                paths.push((
                    labels.clone(),
                    next_weight.times(&fst.get_finalweight(next_state).expect("valid final state")),
                ));
            } else {
                visit(fst, next_state, labels, &next_weight, paths);
            }

            if ilabel != 0 || olabel != 0 {
                labels.pop();
            }
        }
    }

    let mut paths = Vec::new();
    visit(
        fst,
        fst.get_start().expect("FST has a start state"),
        &mut Vec::new(),
        &TestWeight::one(),
        &mut paths,
    );
    paths
}

fn assert_same_paths(mut actual: Vec<Path>, expected: Vec<Path>) {
    assert_eq!(actual.len(), expected.len(), "path counts differ");
    for (labels, weight) in expected {
        let matched = actual.iter().position(|(actual_labels, actual_weight)| {
            *actual_labels == labels && actual_weight.approx_eq(&weight, None)
        });
        assert!(
            matched.is_some(),
            "missing path {labels:?} with weight {weight}; actual paths: {actual:?}"
        );
        actual.remove(matched.unwrap());
    }
}

#[test]
fn shortest_paths_match_python_nbest_fixtures() {
    let input = load_fst(include_str!("data/nbest/test_01.txt"));

    for n in 1..=5 {
        let expected_path = match n {
            1 => include_str!("data/nbest/test_01_nbest_1_tropical.txt"),
            2 => include_str!("data/nbest/test_01_nbest_2_tropical.txt"),
            3 => include_str!("data/nbest/test_01_nbest_3_tropical.txt"),
            4 => include_str!("data/nbest/test_01_nbest_4_tropical.txt"),
            5 => include_str!("data/nbest/test_01_nbest_5_tropical.txt"),
            _ => unreachable!(),
        };
        let expected = load_fst(expected_path);
        let actual: TestFst = shortest_paths(input.clone(), n, false).expect("shortest paths");

        assert_same_paths(collect_paths(&actual), collect_paths(&expected));
    }
}
