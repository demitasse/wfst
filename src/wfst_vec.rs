// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.

//! A mutable [`VecFst`] implementation backed by owned vectors.
//!
//! Cloning a `VecFst` copies its graph data, so mutations to the clone do not
//! affect the original. Arc iterators own a snapshot of the state's outgoing
//! arcs and therefore remain independent of later mutations.

extern crate serde;
use self::serde::{Deserialize, Serialize};

use super::semiring::Weight;
use super::{Arc, ExpandedFst, Fst, FstError, Label, MutableFst, StateId};

use std::fmt;

////////// ARC
#[derive(PartialEq, Clone, Debug, Serialize, Deserialize)]
pub struct StdArc<W: Weight> {
    ilabel: Label,
    olabel: Label,
    weight: W,
    nextstate: StateId,
}

impl<W: Weight> StdArc<W> {
    /// Creates an arc with input/output labels, a weight, and destination.
    pub fn new(i: Label, o: Label, w: W, s: StateId) -> Self {
        StdArc {
            ilabel: i,
            olabel: o,
            weight: w,
            nextstate: s,
        }
    }
}

impl<W: Weight> Arc<W> for StdArc<W> {
    fn ilabel(&self) -> Label {
        self.ilabel
    }
    fn olabel(&self) -> Label {
        self.olabel
    }
    fn weight(&self) -> W {
        self.weight.clone()
    }
    fn nextstate(&self) -> StateId {
        self.nextstate
    }
}

#[derive(Debug)]
/// Snapshot iterator over a state's outgoing arcs.
pub struct VecArcIterator<W: Weight> {
    arcs: std::vec::IntoIter<StdArc<W>>,
}

impl<W: Weight> Iterator for VecArcIterator<W> {
    type Item = StdArc<W>;

    fn next(&mut self) -> Option<Self::Item> {
        self.arcs.next()
    }
}

////////// STATE
#[derive(Clone, Debug, Serialize, Deserialize)]
/// A state containing a final weight and outgoing arcs.
pub struct VecState<W: Weight> {
    finalweight: W,
    arcs: Vec<StdArc<W>>,
}

impl<W: Weight> VecState<W> {
    fn new(finalweight: W) -> VecState<W> {
        VecState {
            finalweight,
            arcs: Vec::new(),
        }
    }
}

////////// FST
/// A mutable in-memory FST with contiguous, index-based state IDs.
///
/// Use [`MutableFst`] to add states and arcs. State-specific operations return
/// [`FstError`] when given an ID that is not present in the graph.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VecFst<W: Weight> {
    states: Vec<VecState<W>>,
    startstate: Option<StateId>,
    isyms: Option<Vec<String>>,
    osyms: Option<Vec<String>>,
}

impl<W: Weight> VecFst<W> {
    /// Creates an empty FST with no start state or symbol tables.
    pub fn new() -> Self {
        VecFst {
            states: Vec::new(),
            startstate: None,
            isyms: None,
            osyms: None,
        }
    }

    fn validate_state(&self, id: StateId) -> Result<usize, FstError> {
        let index = id.index();
        if index < self.states.len() {
            Ok(index)
        } else {
            Err(FstError::InvalidState {
                state: id,
                state_count: self.states.len(),
            })
        }
    }

    /// Returns the final weight for a valid state ID.
    pub fn try_get_finalweight(&self, id: StateId) -> Result<W, FstError> {
        let index = self.validate_state(id)?;
        Ok(self.states[index].finalweight.clone())
    }

    /// Returns a snapshot iterator over a valid state's outgoing arcs.
    pub fn try_arc_iter(&self, id: StateId) -> Result<VecArcIterator<W>, FstError> {
        let index = self.validate_state(id)?;
        Ok(VecArcIterator {
            arcs: self.states[index].arcs.clone().into_iter(),
        })
    }

    /// Sets the start state, returning an error for an invalid state ID.
    pub fn try_set_start(&mut self, id: StateId) -> Result<(), FstError> {
        self.validate_state(id)?;
        self.startstate = Some(id);
        Ok(())
    }

    /// Deletes a state and repairs references and indices in the remaining graph.
    pub fn try_del_state(&mut self, id: StateId) -> Result<(), FstError> {
        let index = self.validate_state(id)?;
        self.states.remove(index);
        if self.startstate == Some(id) {
            self.startstate = None;
        } else if let Some(startstate) = self.startstate
            && startstate > id
        {
            self.startstate = Some(StateId::new(startstate.index() - 1));
        }
        for state in &mut self.states {
            state.arcs.retain_mut(|arc| {
                if arc.nextstate == id {
                    false
                } else {
                    if arc.nextstate > id {
                        arc.nextstate = StateId::new(arc.nextstate.index() - 1);
                    }
                    true
                }
            });
        }
        Ok(())
    }

    /// Deletes several states after validating all IDs.
    ///
    /// Duplicate IDs are ignored. Validation occurs before mutation, so an
    /// invalid ID leaves the graph unchanged.
    pub fn try_del_states<I>(&mut self, states: I) -> Result<(), FstError>
    where
        I: IntoIterator<Item = StateId>,
    {
        let mut states = states.into_iter().collect::<Vec<_>>();
        for &state in &states {
            self.validate_state(state)?;
        }
        states.sort_unstable();
        states.dedup();
        for state in states.into_iter().rev() {
            self.try_del_state(state)?;
        }
        Ok(())
    }

    /// Adds an arc if both endpoint IDs exist.
    pub fn try_add_arc(
        &mut self,
        source: StateId,
        target: StateId,
        ilabel: Label,
        olabel: Label,
        weight: W,
    ) -> Result<(), FstError> {
        let source = self.validate_state(source)?;
        self.validate_state(target)?;
        self.states[source]
            .arcs
            .push(StdArc::new(ilabel, olabel, weight, target));
        Ok(())
    }

    /// Sets the final weight of a valid state.
    pub fn try_set_finalweight(&mut self, id: StateId, finalweight: W) -> Result<(), FstError> {
        let index = self.validate_state(id)?;
        self.states[index].finalweight = finalweight;
        Ok(())
    }
}

impl<W: Weight> Default for VecFst<W> {
    fn default() -> Self {
        Self::new()
    }
}

impl<W: Weight> Fst<W> for VecFst<W> {
    type Arc = StdArc<W>;
    type Iter = VecArcIterator<W>;
    type Symtab = Vec<String>;

    fn get_start(&self) -> Option<StateId> {
        self.startstate
    }

    fn get_finalweight(&self, id: StateId) -> Result<W, FstError> {
        self.try_get_finalweight(id)
    }

    fn arc_iter(&self, id: StateId) -> Result<Self::Iter, FstError> {
        self.try_arc_iter(id)
    }

    fn get_isyms(&self) -> Option<Self::Symtab> {
        self.isyms.clone()
    }

    fn get_osyms(&self) -> Option<Self::Symtab> {
        self.osyms.clone()
    }

    fn is_final(&self, id: StateId) -> Result<bool, FstError> {
        Ok(self.get_finalweight(id)?.ne(&W::zero()))
    }
}

impl<W: Weight> MutableFst<W> for VecFst<W> {
    fn new() -> Self {
        VecFst::new()
    }

    fn set_start(&mut self, id: StateId) -> Result<(), FstError> {
        self.try_set_start(id)
    }

    fn add_state(&mut self, finalweight: W) -> StateId {
        let id = StateId::new(self.states.len());
        self.states.push(VecState::new(finalweight));
        id
    }

    fn del_state(&mut self, id: StateId) -> Result<(), FstError> {
        self.try_del_state(id)
    }

    fn del_states<T: IntoIterator<Item = StateId>>(&mut self, states: T) -> Result<(), FstError> {
        self.try_del_states(states)
    }

    fn add_arc(
        &mut self,
        source: StateId,
        target: StateId,
        ilabel: Label,
        olabel: Label,
        weight: W,
    ) -> Result<(), FstError> {
        self.try_add_arc(source, target, ilabel, olabel, weight)
    }

    fn set_finalweight(&mut self, id: StateId, finalweight: W) -> Result<(), FstError> {
        self.try_set_finalweight(id, finalweight)
    }

    fn set_isyms<T: IntoIterator<Item = String>>(&mut self, symtab: T) {
        let mut v = Vec::new();
        for s in symtab {
            v.push(s)
        }
        self.isyms = Some(v)
    }

    fn set_osyms<T: IntoIterator<Item = String>>(&mut self, symtab: T) {
        let mut v = Vec::new();
        for s in symtab {
            v.push(s)
        }
        self.osyms = Some(v)
    }

    fn del_isyms(&mut self) {
        self.isyms = None;
    }

    fn del_osyms(&mut self) {
        self.osyms = None;
    }
}

impl<W: Weight> ExpandedFst<W> for VecFst<W> {
    fn get_numstates(&self) -> usize {
        self.states.len()
    }
}

impl<W: Weight + fmt::Display> fmt::Display for VecFst<W> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fn helper<W: Weight + fmt::Display>(
            f: &VecFst<W>,
            i: usize,
            mut s: String,
        ) -> Result<String, fmt::Error> {
            let state = &f.states[i];
            for arc in &state.arcs {
                s.push_str(&format!("{}\t{}", i, arc.nextstate.index()));
                //String input label if mapping exists (output `_` if map not complete)
                if let Some(ref syms) = f.isyms {
                    s.push_str(&format!(
                        "\t{}",
                        syms.get(arc.ilabel).map(String::as_str).unwrap_or("_")
                    ));
                } else {
                    s.push_str(&format!("\t{}", arc.ilabel));
                }
                //String output label if mapping exists (output `_` if map not complete)
                if let Some(ref syms) = f.osyms {
                    s.push_str(&format!(
                        "\t{}",
                        syms.get(arc.olabel).map(String::as_str).unwrap_or("_")
                    ));
                } else {
                    s.push_str(&format!("\t{}", arc.olabel));
                }
                //Don't output weight field if equal to W::one
                if arc.weight == W::one() {
                    s.push('\n');
                } else {
                    s.push_str(&format!("\t{}\n", arc.weight));
                }
            }
            let id = StateId::new(i);
            if f.is_final(id).map_err(|_| fmt::Error)? {
                s.push_str(&format!("{}", id.index()));
                //Don't output weight field if equal to W::one
                let weight = f.get_finalweight(id).map_err(|_| fmt::Error)?;
                if weight == W::one() {
                    s.push('\n');
                } else {
                    s.push_str(&format!("\t{}\n", weight));
                }
            }
            Ok(s)
        }
        let mut s = String::new();
        //Start state must be in first line
        if let Some(startstate) = self.startstate {
            s = helper(self, startstate.index(), s)?;
        }
        //Remaining states
        for i in 0..self.states.len() {
            if self
                .startstate
                .is_some_and(|startstate| i == startstate.index())
            {
                continue;
            }
            s = helper(self, i, s)?;
        }
        write!(f, "{}", s.trim())
    }
}
