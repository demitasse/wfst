// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.
//
// This file contains portions of code ported from CMU Sphinx
// (http://cmusphinx.sourceforge.net/) under the following copyright
// and attribution:
//
// """
// Copyright 1999-2012 Carnegie Mellon University.
// Portions Copyright 2002 Sun Microsystems, Inc.
// Portions Copyright 2002 Mitsubishi Electric Research Laboratories.
// All Rights Reserved.  Use is subject to license terms.
//
// See the file "LICENCE.cmusphinx" for information on usage and
// redistribution of this file, and for a DISCLAIMER OF ALL
// WARRANTIES.
// """
////////////////////////////////////////////////////////////////////////////////

//! This module implements the generic WFST algorithms. See the source
//! files `main_wfst.rs` for simple examples of intended use.

// TODO:
//   -- We can still improve the implementations here to loosen the
//      type requirements, e.g. have `reverse` work for any input fst
//      type.
use super::semiring::Weight;
use super::{Arc, ExpandedFst, FstError, MutableFst, StateId};

use std::fmt;
use std::vec::Vec;

#[derive(Clone, Debug, Eq, PartialEq)]
/// An error encountered while validating or running an FST algorithm.
pub enum AlgorithmError {
    /// The FST has no start state.
    MissingStartState,
    /// An operation requiring a final state found none.
    MissingFinalState,
    /// The requested determinization step is not implemented.
    DeterminizationUnsupported,
    /// An arc or start state refers to a state outside the FST.
    InvalidState(StateId),
    /// A checked FST operation failed.
    Fst(FstError),
}

impl fmt::Display for AlgorithmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingStartState => f.write_str("FST has no start state"),
            Self::MissingFinalState => f.write_str("FST has no final state"),
            Self::DeterminizationUnsupported => f.write_str("determinization is not implemented"),
            Self::InvalidState(state) => {
                write!(f, "FST contains invalid state ID {}", state.index())
            }
            Self::Fst(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for AlgorithmError {}

impl From<FstError> for AlgorithmError {
    fn from(error: FstError) -> Self {
        Self::Fst(error)
    }
}

/// Checks that the start state and every arc destination are valid.
pub fn validate<W: Weight, F: ExpandedFst<W>>(fst: &F) -> Result<(), AlgorithmError> {
    let state_count = fst.get_numstates();
    if let Some(start) = fst.get_start()
        && start.index() >= state_count
    {
        return Err(AlgorithmError::InvalidState(start));
    }

    for index in 0..state_count {
        let state = StateId::new(index);
        for arc in fst.arc_iter(state)? {
            let target = arc.nextstate();
            if target.index() >= state_count {
                return Err(AlgorithmError::InvalidState(target));
            }
        }
    }
    Ok(())
}

/// Extends an `Fst` to a single final state.
///  
/// It adds a new final state with a semiring's "one" final weight and
/// connects the current final states to it using epsilon transitions
/// with weight equal to the original final state's weight.
///
/// The FST must have a start state and all referenced state IDs must be valid.
pub fn extendfinal<W: Weight, F: ExpandedFst<W> + MutableFst<W>>(
    mut fst: F,
) -> Result<F, AlgorithmError> {
    validate(&fst)?;
    if fst.get_start().is_none() {
        return Err(AlgorithmError::MissingStartState);
    }

    //Collect current final states
    let mut finalstates: Vec<StateId> = Vec::new();
    for i in 0..fst.get_numstates() {
        let state = StateId::new(i);
        if fst.is_final(state)? {
            finalstates.push(state)
        }
    }

    //Add single new final state and link with epsilon transitions
    let newfinal = fst.add_state(W::one());
    for state in finalstates {
        let finalweight = fst.get_finalweight(state)?;
        fst.add_arc(state, newfinal, 0, 0, finalweight)?;
        fst.set_finalweight(state, W::zero())?;
    }
    Ok(fst)
}

/// Undoes [`extendfinal`] for an FST with one final state.
///
/// This operation assumes the FST was produced by `extendfinal`; it removes
/// the first final state it finds and treats epsilon arcs to it as transferred
/// final weights.
pub fn unextendfinal<W: Weight, F: ExpandedFst<W> + MutableFst<W>>(
    mut fst: F,
) -> Result<F, AlgorithmError> {
    validate(&fst)?;
    //Find final state (assuming only one exists)
    let mut finalstate = None;
    for index in 0..fst.get_numstates() {
        let state = StateId::new(index);
        if fst.is_final(state)? {
            finalstate = Some(state);
            break;
        }
    }
    let finalstate = finalstate.ok_or(AlgorithmError::MissingFinalState)?;

    //Transfer finalweight from final arcs to new final states
    for i in 0..fst.get_numstates() {
        let state = StateId::new(i);
        for arc in fst.arc_iter(state)? {
            if arc.ilabel() == 0 && arc.olabel() == 0 && arc.nextstate() == finalstate {
                fst.set_finalweight(state, arc.weight())?;
            }
        }
    }
    fst.del_state(finalstate)?;
    Ok(fst)
}

/// Reverses an `Fst`: If the input fst transduces string x to y with
/// weight a, then the reverse transduces the reverse of x to the
/// reverse of y with weight a.reverse().
///
/// The output uses the same state indices and swaps input/output symbol
/// tables. Invalid state references and a missing start state are reported.
pub fn reverse<W: Weight, F: ExpandedFst<W> + MutableFst<W>, O: MutableFst<W>>(
    ifst: F,
) -> Result<O, AlgorithmError> {
    let ifst = extendfinal(ifst)?;
    let start = ifst.get_start().ok_or(AlgorithmError::MissingStartState)?;
    //Swap symbol tables
    let mut ofst = O::new();
    if let Some(osyms) = ifst.get_osyms() {
        ofst.set_isyms(osyms);
    }
    if let Some(isyms) = ifst.get_isyms() {
        ofst.set_osyms(isyms);
    }
    //Set start/end states
    for i in 0..ifst.get_numstates() {
        ofst.add_state(W::zero());
        let state = StateId::new(i);
        if ifst.is_final(state)? {
            ofst.set_start(state)?;
        }
    }
    ofst.set_finalweight(start, W::one())?;
    //Create reversed arcs
    for i in 0..ifst.get_numstates() {
        let state = StateId::new(i);
        for arc in ifst.arc_iter(state)? {
            ofst.add_arc(
                arc.nextstate(),
                state,
                arc.ilabel(),
                arc.olabel(),
                arc.weight().reverse(),
            )?;
        }
    }
    Ok(ofst)
}

pub mod connect;
pub mod shortestpath;
