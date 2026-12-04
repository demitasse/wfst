use wfst::Arc;
use wfst::ExpandedFst;
use wfst::Fst;
use wfst::MutableFst;
use wfst::StateId;
use wfst::algorithms::AlgorithmError;
use wfst::algorithms::connect::connect;
use wfst::algorithms::shortestpath::{shortest_distance, shortest_paths};
use wfst::semiring::Weight;
use wfst::semiring::floatweight::TropicalWeight;
use wfst::wfst_vec::VecFst;

type Weight32 = TropicalWeight<f32>;
type TestFst = VecFst<Weight32>;

fn linear_fst(state_count: usize) -> TestFst {
    let mut fst = TestFst::new();
    let states = (0..state_count)
        .map(|index| {
            fst.add_state(if index + 1 == state_count {
                Weight32::one()
            } else {
                Weight32::zero()
            })
        })
        .collect::<Vec<_>>();
    if let Some(&start) = states.first() {
        fst.set_start(start).unwrap();
    }
    for pair in states.windows(2) {
        fst.add_arc(pair[0], pair[1], 1, 1, Weight32::one())
            .unwrap();
    }
    fst
}

#[test]
fn clone_and_shortest_distance_do_not_mutate_the_original_fst() {
    let fst = linear_fst(2);
    let final_state = StateId::new(1);
    let original_arc_count = fst.arc_iter(StateId::new(0)).unwrap().count();

    let mut clone = fst.clone();
    clone
        .set_finalweight(final_state, Weight32::zero())
        .unwrap();
    assert!(fst.is_final(final_state).unwrap());

    shortest_distance(fst.clone()).expect("shortest distance");
    assert!(fst.is_final(final_state).unwrap());
    assert_eq!(
        fst.arc_iter(StateId::new(0)).unwrap().count(),
        original_arc_count
    );
}

#[test]
fn deleting_states_repairs_ids_and_allows_deleting_the_start() {
    let mut fst = linear_fst(3);
    fst.set_start(StateId::new(1)).unwrap();
    fst.del_state(StateId::new(0)).unwrap();
    assert_eq!(fst.get_start(), Some(StateId::new(0)));
    assert_eq!(
        fst.arc_iter(StateId::new(0))
            .unwrap()
            .next()
            .unwrap()
            .nextstate(),
        StateId::new(1)
    );
    assert!(fst.is_final(StateId::new(1)).unwrap());

    fst.del_state(StateId::new(0)).unwrap();
    assert_eq!(fst.get_start(), None);
    assert_eq!(fst.get_numstates(), 1);
}

#[test]
fn checked_state_operations_report_invalid_ids_without_mutating() {
    let mut fst = linear_fst(1);
    let invalid = StateId::new(3);

    assert!(fst.try_get_finalweight(invalid).is_err());
    assert!(fst.try_arc_iter(invalid).is_err());
    assert!(fst.try_set_start(invalid).is_err());
    assert!(fst.try_del_state(invalid).is_err());
    assert!(
        fst.try_add_arc(StateId::new(0), invalid, 1, 1, Weight32::one())
            .is_err()
    );
    assert!(fst.try_del_states([StateId::new(0), invalid]).is_err());
    assert_eq!(fst.get_numstates(), 1);
}

#[test]
fn connect_handles_deep_paths_and_graphs_without_successful_paths() {
    let deep = connect(linear_fst(20_000)).unwrap();
    assert_eq!(deep.get_numstates(), 20_000);

    let mut unsuccessful = TestFst::new();
    let start = unsuccessful.add_state(Weight32::zero());
    unsuccessful.add_state(Weight32::one());
    unsuccessful.set_start(start).unwrap();
    let trimmed = connect(unsuccessful).unwrap();
    assert_eq!(trimmed.get_numstates(), 0);
    assert_eq!(trimmed.get_start(), None);
}

#[test]
fn shortest_path_errors_are_explicit() {
    let fst = linear_fst(2);
    assert_eq!(
        shortest_paths::<Weight32, _, TestFst>(fst.clone(), 1, true).unwrap_err(),
        AlgorithmError::DeterminizationUnsupported
    );

    let empty = TestFst::new();
    assert_eq!(
        shortest_distance(empty).unwrap_err(),
        AlgorithmError::MissingStartState
    );
    assert_eq!(
        shortest_paths::<Weight32, _, TestFst>(TestFst::new(), 1, false).unwrap_err(),
        AlgorithmError::MissingStartState
    );
    assert_eq!(
        shortest_paths::<Weight32, _, TestFst>(TestFst::new(), 0, false)
            .unwrap()
            .get_numstates(),
        0
    );
}
