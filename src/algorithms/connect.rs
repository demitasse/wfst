// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.

//! Removes states that are not on a successful path.

use std::collections::HashSet;

use super::super::semiring::Weight;
use super::super::{Arc, ExpandedFst, Fst, MutableFst, StateId};
use super::{AlgorithmError, validate};

fn accessible_states<W: Weight, F: Fst<W>>(fst: &F) -> Result<HashSet<StateId>, AlgorithmError> {
    let mut accessible = HashSet::new();
    let mut stack = fst.get_start().into_iter().collect::<Vec<_>>();

    while let Some(state) = stack.pop() {
        if accessible.insert(state) {
            stack.extend(fst.arc_iter(state)?.map(|arc| arc.nextstate()));
        }
    }

    Ok(accessible)
}

fn coaccessible_states<W: Weight, F: ExpandedFst<W>>(
    fst: &F,
) -> Result<HashSet<StateId>, AlgorithmError> {
    let mut predecessors = vec![Vec::new(); fst.get_numstates()];
    let mut stack = Vec::new();

    for index in 0..fst.get_numstates() {
        let state = StateId::new(index);
        if fst.is_final(state)? {
            stack.push(state);
        }
        for arc in fst.arc_iter(state)? {
            predecessors[arc.nextstate().index()].push(state);
        }
    }

    let mut coaccessible = HashSet::new();
    while let Some(state) = stack.pop() {
        if coaccessible.insert(state) {
            stack.extend(predecessors[state.index()].iter().copied());
        }
    }

    Ok(coaccessible)
}

/// Trims an FST, removing states and arcs that are not on a successful path.
///
/// A successful path starts at the start state and ends at a state with a
/// non-zero final weight. If no successful path exists, the returned FST is
/// empty. Invalid start or arc destinations are reported as
/// [`AlgorithmError`].
pub fn connect<W: Weight, F: ExpandedFst<W> + MutableFst<W>>(
    mut fst: F,
) -> Result<F, AlgorithmError> {
    validate(&fst)?;
    let accessible = accessible_states(&fst)?;
    let coaccessible = coaccessible_states(&fst)?;
    let to_delete = (0..fst.get_numstates())
        .map(StateId::new)
        .filter(|state| !accessible.contains(state) || !coaccessible.contains(state))
        .collect::<Vec<_>>();

    fst.del_states(to_delete)?;
    Ok(fst)
}
