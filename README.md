# WFST: Weighted Finite-State Transducers

This crate provides weighted finite-state transducers (WFSTs), semiring
weights, graph algorithms, and utilities for reading and writing FSTs.
A transducer arc carries an input label, an output label, a weight, and a
destination state. States carry final weights; a start state and a path from
the start to a final state describe a successful transduction.

The design follows Mehryar Mohri, Fernando Pereira, and Michael Riley, “The
design principles of a weighted finite-state transducer library,”
*Theoretical Computer Science* 231(1), 2000.

## Quick start

`VecFst` is the provided mutable, in-memory implementation. This example builds
a two-state transducer, inspects an arc, computes shortest distances, and
round-trips the graph through the binary format:

```rust
use wfst::algorithms::shortestpath::shortest_distance;
use wfst::semiring::Weight;
use wfst::semiring::floatweight::TropicalWeight;
use wfst::wfst_io::{deserialise, serialise};
use wfst::wfst_vec::VecFst;
use wfst::{Arc, ExpandedFst, Fst, MutableFst};

type W = TropicalWeight<f32>;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fst = VecFst::<W>::new();
    let start = fst.add_state(W::zero());
    let final_state = fst.add_state(W::new(Some(0.25)));
    fst.set_start(start)?;
    fst.add_arc(start, final_state, 10, 20, W::new(Some(0.75)))?;

    let arc = fst.arc_iter(start)?.next().expect("one outgoing arc");
    assert_eq!((arc.ilabel(), arc.olabel()), (10, 20));
    assert!(fst.is_final(final_state)?);

    let distances = shortest_distance(fst.clone())?;
    assert_eq!(distances.len(), fst.get_numstates() + 1);

    let bytes = serialise(&fst)?;
    let decoded: VecFst<W> = deserialise(&bytes)?;
    assert_eq!(decoded.get_numstates(), 2);
    Ok(())
}
```

In the tropical semiring, `zero()` is positive infinity and `one()` is zero;
path weights compose by addition, while alternatives combine by taking the
minimum. Other built-in weights include log and min-max weights, each available
at 32-bit and 64-bit precision.

## Building and inspecting transducers

Use `StateId` to identify states. `add_state` returns a new ID, and the first
state is not automatically the start state: set it explicitly with
`set_start`. FST operations that use a state ID return `Result`, so invalid
IDs are reported rather than silently accepted.

```rust
use wfst::semiring::Weight;
use wfst::semiring::floatweight::TropicalWeight;
use wfst::wfst_vec::VecFst;
use wfst::{Fst, MutableFst, StateId};

type W = TropicalWeight<f32>;
let mut fst = VecFst::<W>::new();
let start = fst.add_state(W::zero());
let end = fst.add_state(W::one());
fst.set_start(start)?;
fst.add_arc(start, end, 1, 2, W::one())?;

assert_eq!(fst.get_start(), Some(start));
assert!(fst.is_final(end)?);
assert!(fst.get_finalweight(StateId::new(99)).is_err());
# Ok::<(), Box<dyn std::error::Error>>(())
```

`VecFst` owns its graph data. Cloning it creates an independent graph, and
arc iteration yields a snapshot of the selected state's outgoing arcs. Deleting
a state removes arcs pointing to it and updates the IDs of states after it;
IDs are indices, so retain and update them accordingly after deletion.

## Algorithms

The algorithms are available under `wfst::algorithms`:

- `connect` trims states that are not both reachable from the start and able
  to reach a final state. A graph with no successful path becomes empty.
- `extendfinal` and `unextendfinal` convert between multiple final states and
  a single final-state representation.
- `reverse` reverses input and output strings while preserving path weights
  according to the weight type's `reverse` operation.
- `shortestpath::shortest_distance` computes distances from each state to a
  final state. `shortestpath::shortest_paths` constructs an FST containing up
  to the requested number of best paths.

These algorithms return `Result`; errors include missing start/final states,
invalid graph state IDs, and unsupported operations. Determinization is not
implemented: requesting deterministic shortest paths returns an explicit
`AlgorithmError::DeterminizationUnsupported`. Requesting zero paths produces
an empty FST.

## Text and binary I/O

The `wfstcompile` and `wfstprint` binaries convert between AT&T FSM text and
the crate's binary format using standard input and output. For example:

```console
$ printf '0 1 4 9 0.5\n1\n' | wfstcompile | wfstprint
0	1	4	9	0.5
1
```

The text parser accepts blank lines and compacts sparse external state IDs.
Labels are numeric unless symbol tables are supplied. The first state
encountered in the input becomes the start state.

The library API is in `wfst::wfst_io`. `serialise` and `deserialise` wrap a
value in a format header containing a magic signature, version, and stable
type tag. Built-in `VecFst` weight types have stable tags. To use these
functions for a custom serialized type, implement `StableTypeTag` with a
unique tag that remains stable across releases.

Version 0.7 introduced this format and does not read files produced by earlier
versions. Recompile older FSTs from their source text.

## Rust and attribution

The crate uses Rust 2024 and requires Rust 1.85 or newer.

This is a re-implementation containing ported fragments from OpenFst and CMU
Sphinx. See the `LICENCE` and `LICENCE.cmusphinx` files for applicable
copyright, attribution, and license details.
