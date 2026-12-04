// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.
////////////////////////////////////////////////////////////////////////////////

#![doc = include_str!("../README.md")]

use serde::{Deserialize, Serialize};
use std::fmt;
use std::fmt::Debug;

////////////////////////////////////////////////////////////////////////////////
////////// SEMIRING MODULE PROVIDES WEIGHT TYPES
////////////////////////////////////////////////////////////////////////////////
pub mod semiring;
use semiring::Weight;

////////////////////////////////////////////////////////////////////////////////
////////// FST AND MUTABLE FST INTERFACES
////////////////////////////////////////////////////////////////////////////////

// This interface is informed by Section 4.1 of:
// Mehryar Mohri, Fernando Pereira, and Michael Riley. "The design
// principles of a weighted finite-state transducer library."
// Theoretical Computer Science 231.1 (2000): 17-32.
pub type Label = usize;

/// An index identifying a state in an FST.
///
/// IDs are local to an FST and are not stable when states are deleted. Use
/// [`StateId::new`] to construct an ID and [`StateId::index`] to inspect its
/// numeric index.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct StateId(usize);

impl StateId {
    /// Creates a state ID from an index.
    ///
    /// This does not check whether the index exists in a particular FST;
    /// operations on an FST report an invalid ID through [`FstError`].
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns this state's numeric index.
    pub const fn index(self) -> usize {
        self.0
    }
}

impl From<usize> for StateId {
    fn from(index: usize) -> Self {
        Self::new(index)
    }
}

impl From<StateId> for usize {
    fn from(state: StateId) -> Self {
        state.index()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
/// An error from an FST operation that refers to an invalid state.
pub enum FstError {
    InvalidState { state: StateId, state_count: usize },
}

impl fmt::Display for FstError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidState { state, state_count } => write!(
                f,
                "state {} is out of bounds for an FST with {state_count} states",
                state.index()
            ),
        }
    }
}

impl std::error::Error for FstError {}

/// Read-only access to a weighted finite-state transducer.
///
/// State IDs are checked by state-specific operations; methods that receive an
/// invalid ID return [`FstError`]. Arc iterators yield outgoing arcs from one
/// state.
pub trait Fst<W: Weight>: Debug {
    type Arc: Arc<W>;
    type Iter: Iterator<Item = Self::Arc>;
    type Symtab: IntoIterator<Item = String>;
    /// Returns the start state, if one has been set.
    fn get_start(&self) -> Option<StateId>;
    /// Returns a state's final weight, or an error for an invalid ID.
    fn get_finalweight(&self, _: StateId) -> Result<W, FstError>;
    /// Returns an iterator over a state's outgoing arcs.
    fn arc_iter(&self, _: StateId) -> Result<Self::Iter, FstError>;
    /// Returns the input symbol table, if present.
    fn get_isyms(&self) -> Option<Self::Symtab>;
    /// Returns the output symbol table, if present.
    fn get_osyms(&self) -> Option<Self::Symtab>;
    /// Reports whether a state has a non-zero final weight.
    fn is_final(&self, _: StateId) -> Result<bool, FstError>;
}

// This interface defined by looking at OpenFST (C++ and Java
// interfaces):
pub trait MutableFst<W: Weight>: Fst<W> {
    /// Creates an empty FST.
    fn new() -> Self;
    /// Sets the start state, returning an error if `id` is invalid.
    fn set_start(&mut self, id: StateId) -> Result<(), FstError>;
    /// Adds a state with the given final weight and returns its ID.
    fn add_state(&mut self, finalweight: W) -> StateId;
    /// Deletes a state. Implementations may update IDs of remaining states.
    fn del_state(&mut self, _: StateId) -> Result<(), FstError>;
    /// Deletes several states, returning an error if any ID is invalid.
    fn del_states<T: IntoIterator<Item = StateId>>(&mut self, states: T) -> Result<(), FstError>;
    /// Adds an arc between existing states.
    fn add_arc(
        &mut self,
        source: StateId,
        target: StateId,
        ilabel: Label,
        olabel: Label,
        weight: W,
    ) -> Result<(), FstError>;
    /// Changes the final weight of an existing state.
    fn set_finalweight(&mut self, id: StateId, finalweight: W) -> Result<(), FstError>;
    /// Replaces the input symbol table.
    fn set_isyms<T: IntoIterator<Item = String>>(&mut self, symtab: T);
    /// Replaces the output symbol table.
    fn set_osyms<T: IntoIterator<Item = String>>(&mut self, symtab: T);
    /// Removes the input symbol table.
    fn del_isyms(&mut self);
    /// Removes the output symbol table.
    fn del_osyms(&mut self);
}

/// An FST with a known state count and cloneable graph representation.
pub trait ExpandedFst<W: Weight>: Fst<W> + Clone {
    /// Returns the number of states.
    fn get_numstates(&self) -> usize;
}

/// An arc exposing input/output labels, a weight, and a destination state.
pub trait Arc<W: Weight>: PartialEq + Debug + Clone {
    /// Returns the input label.
    fn ilabel(&self) -> Label;
    /// Returns the output label.
    fn olabel(&self) -> Label;
    /// Returns the arc weight.
    fn weight(&self) -> W;
    /// Returns the destination state.
    fn nextstate(&self) -> StateId;
}

////////////////////////////////////////////////////////////////////////////////
////////// GENERIC FST ALGORITHMS
////////////////////////////////////////////////////////////////////////////////
pub mod algorithms;
pub mod utils;

////////////////////////////////////////////////////////////////////////////////
////////// SPECIFIC FST IMPLEMENTATIONS
////////////////////////////////////////////////////////////////////////////////
pub mod wfst_vec;

////////////////////////////////////////////////////////////////////////////////
////////// HELPER MODULES
////////////////////////////////////////////////////////////////////////////////
#[macro_use]
pub mod wfst_io;
