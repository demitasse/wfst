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

//! This module implements the shortest path algorithm described in:
//!
//! Mehryar Mohri and Michael Riley. "An efficient algorithm for the
//! N-best-strings problem," In: *Proceedings of the International
//! Conference on Spoken Language Processing 2002* (ICSLP'02), Denver,
//! Colorado, September 2002.
//!
//! See the source file `example_shortestpath.rs` for a simple example
//! of intended use.

use std::cmp::Ordering;

use super::super::semiring::{NaturalLess, Weight};
use super::super::utils::{ComparatorHeap, LinkedHashSet};
use super::super::wfst_vec::VecFst;
use super::super::{Arc, ExpandedFst, Fst, MutableFst, StateId};
use super::{AlgorithmError, extendfinal, reverse};

////////////////////////////////////////////////////////////////////////////////
// State and accumulated weight for a candidate path.
#[derive(Clone, Debug)]
struct Pair<W: Weight>(StateId, W);

#[derive(Clone, Debug)]
struct QueueItem<W: Weight> {
    id: usize,
    pair: Pair<W>,
    parent: Option<usize>,
    arc: Option<(usize, usize, W)>,
}
////////////////////////////////////////////////////////////////////////////////

/// Calculates the shortest distance from each state to a final state.
///
/// The returned vector is indexed by state ID. It contains one additional
/// entry for the superfinal state created while calculating distances; the
/// original states retain their indices. Unreachable states have the weight
/// type's `zero()` distance. The input graph must have a valid start state and
/// valid arc destinations.
pub fn shortest_distance<W: Weight, F: ExpandedFst<W> + MutableFst<W>>(
    ifst: F,
) -> Result<Vec<W>, AlgorithmError> {
    let revfst: VecFst<_> = reverse(ifst)?;
    let nstates = revfst.get_numstates();

    let mut d: Vec<W> = Vec::with_capacity(nstates);
    let mut r: Vec<W> = Vec::with_capacity(nstates);
    d.resize(nstates, W::zero());
    r.resize(nstates, W::zero());

    let mut queue = LinkedHashSet::new();
    let start = revfst
        .get_start()
        .ok_or(AlgorithmError::MissingStartState)?;
    queue.insert(start);

    d[start.index()] = W::one();
    r[start.index()] = W::one();

    while !queue.is_empty() {
        let Some(s) = queue.pop_front() else {
            break;
        };
        //println!("{:?}", r[s]);

        let rnew = r[s.index()].clone();
        r[s.index()] = W::zero();

        for arc in revfst.arc_iter(s)? {
            let nexts = arc.nextstate();
            //println!("\t{:?}", nexts);
            let dnext = d[nexts.index()].clone();
            let dnextnew = dnext.plus(&rnew.times(&arc.weight()));
            //println!("\t\t{:?} {:?}", dnext, dnextnew);

            if dnext.ne(&dnextnew) {
                d[nexts.index()] = dnextnew;
                r[nexts.index()] = r[nexts.index()].plus(&rnew.times(&arc.weight()));
                if !queue.contains(&nexts) {
                    queue.insert(nexts);
                }
            }
        }
    }
    //println!("{:?}", d);
    Ok(d)
}

/// Builds an FST containing up to `n` shortest paths from the start to a final.
///
/// Set `det` to `false`; determinization is not implemented and `true` returns
/// [`AlgorithmError::DeterminizationUnsupported`]. When `n` is zero, this
/// returns an empty FST. The input must have a valid start state and arc
/// destinations.
pub fn shortest_paths<
    W: Weight + NaturalLess,
    F: ExpandedFst<W> + MutableFst<W>,
    O: MutableFst<W>,
>(
    mut ifst: F,
    n: usize,
    det: bool,
) -> Result<O, AlgorithmError> {
    if det {
        return Err(AlgorithmError::DeterminizationUnsupported);
    }

    //Create output Fst and copy symbol tables
    let mut ofst = O::new();
    if let Some(osyms) = ifst.get_osyms() {
        ofst.set_osyms(osyms);
    }
    if let Some(isyms) = ifst.get_isyms() {
        ofst.set_isyms(isyms);
    }
    if n == 0 {
        return Ok(ofst);
    }

    let d = shortest_distance(ifst.clone())?;
    let compare = |p1: &QueueItem<W>, p2: &QueueItem<W>| -> Ordering {
        let a1 = p1.pair.1.times(&d[p1.pair.0.index()]);
        let a2 = p2.pair.1.times(&d[p2.pair.0.index()]);
        if a1.eq(&a2) {
            // Preserve the established n-best ordering for equal-cost paths.
            p1.id.cmp(&p2.id)
        } else if a1.natural_less(&a2) {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    };
    ifst = extendfinal(ifst)?;
    let nstates = ifst.get_numstates();
    let mut r = vec![0; nstates];

    let mut queue = ComparatorHeap::new(&compare); //Priority Queue
    let i = ifst.get_start().ok_or(AlgorithmError::MissingStartState)?;
    queue.push(QueueItem {
        id: 0,
        pair: Pair(i, W::one()),
        parent: None,
        arc: None,
    });
    let mut statemap = vec![None];
    let mut next_id = 1;

    while !queue.is_empty() {
        let Some(item) = queue.pop() else {
            break;
        };
        let QueueItem {
            id,
            pair: Pair(p, c),
            parent,
            arc,
        } = item;

        let np = ofst.add_state(ifst.get_finalweight(p)?);
        statemap[id] = Some(np);
        if let Some(parent_id) = parent {
            //Add the incoming arc from the previous path state.
            let parent_state = statemap[parent_id].expect("parent path state was emitted");
            let (ilabel, olabel, weight) = arc.expect("non-root path has an incoming arc");
            ofst.add_arc(parent_state, np, ilabel, olabel, weight)?;
        } else {
            ofst.set_start(np)?;
        }

        r[p.index()] += 1;
        if r[p.index()] == n && ifst.is_final(p)? {
            break;
        }

        if r[p.index()] <= n {
            for arc in ifst.arc_iter(p)? {
                let nc = c.times(&arc.weight());
                let child_id = next_id;
                next_id += 1;
                statemap.push(None);
                queue.push(QueueItem {
                    id: child_id,
                    pair: Pair(arc.nextstate(), nc),
                    parent: Some(id),
                    arc: Some((arc.ilabel(), arc.olabel(), arc.weight())),
                });
            }
        }
    }
    Ok(ofst)
}
