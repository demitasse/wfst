// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.

extern crate wfst;

use wfst::algorithms;
use wfst::semiring::Weight;
use wfst::semiring::floatweight::TropicalWeight;
use wfst::wfst_io::{deserialise, deserialise_wrapper, serialise};
use wfst::wfst_vec::{StdArc, VecFst};
use wfst::{Arc, ExpandedFst, Fst, MutableFst, StateId};

fn main() {
    let a = StdArc::new(
        0,
        0,
        TropicalWeight::<f32>::new(Some(12.0000001)),
        StateId::new(1),
    );
    let b = StdArc::new(
        0,
        0,
        TropicalWeight::<f64>::new(Some(12.0000001)),
        StateId::new(1),
    );
    let c = b.clone();

    println!("Weight: {:?}", a.weight());
    println!("Olabel: {:?}", b.olabel());
    println!("Nextstate: {:?}", c.nextstate());
    println!();

    let mut fst = VecFst::<TropicalWeight<f32>>::new();
    let s0 = fst.add_state(TropicalWeight::<f32>::zero());
    let s1 = fst.add_state(TropicalWeight::<f32>::zero());
    let s2 = fst.add_state(TropicalWeight::<f32>::one());
    fst.set_start(s0).unwrap();
    fst.add_arc(s0, s1, 0, 0, TropicalWeight::<f32>::zero())
        .unwrap();
    fst.add_arc(s1, s2, 0, 0, TropicalWeight::<f32>::zero())
        .unwrap();
    fst.add_arc(s1, s2, 0, 0, TropicalWeight::<f32>::zero())
        .unwrap();
    println!("{:?}", fst);
    println!();

    for a in fst.arc_iter(s0).unwrap() {
        println!("{:?}", a);
        fst.add_state(TropicalWeight::new(Some(23.0)));
    }

    //The following is a no-op since there are no arcs from s2
    for a in fst.arc_iter(s2).unwrap() {
        println!("Hello {:?}", a);
        fst.add_state(TropicalWeight::new(Some(23.0)));
    }

    println!();
    println!("{:?}", fst);
    println!();
    println!("Number of states: {}", fst.get_numstates());
    println!("==============================");
    println!();
    fst = algorithms::extendfinal(fst).unwrap();
    println!();
    println!("{:?}", fst);
    println!();
    println!("Number of states: {}", fst.get_numstates());
    println!("==============================");
    println!();
    fst = algorithms::unextendfinal(fst).unwrap();
    println!();
    println!("{:?}", fst);
    println!();
    println!("Number of states: {}", fst.get_numstates());
    println!("==============================");
    println!("reverse()");
    let revfst: VecFst<_> = algorithms::reverse(fst.clone()).unwrap();
    println!();
    println!("{:?}", revfst);
    println!("==============================");
    println!("shortest_distance()");
    let distances = algorithms::shortestpath::shortest_distance(fst.clone()).unwrap();
    println!();
    println!("{:?}", distances);
    println!("==============================");
    println!("shortest_paths()");
    let newfst: VecFst<_> = algorithms::shortestpath::shortest_paths(fst, 1, false).unwrap();
    println!();
    println!("{:?}", newfst);
    println!("==============================");

    let mut fst = VecFst::<TropicalWeight<f32>>::new();
    let s0 = fst.add_state(TropicalWeight::<f32>::zero());
    let s1 = fst.add_state(TropicalWeight::<f32>::zero());
    let s2 = fst.add_state(TropicalWeight::<f32>::one()); //new(Some(0.4)));
    fst.set_start(s0).unwrap();
    fst.add_arc(s0, s1, 1, 4, TropicalWeight::<f32>::one())
        .unwrap();
    fst.add_arc(s1, s2, 2, 5, TropicalWeight::<f32>::new(Some(0.4)))
        .unwrap();
    fst.add_arc(s1, s2, 3, 6, TropicalWeight::<f32>::zero())
        .unwrap();
    fst.set_isyms(["<eps>", "a", "b", "c"].iter().map(|x| String::from(*x)));
    fst.set_osyms(
        ["<eps>", "", "", "", "x", "y", "z"]
            .iter()
            .map(|x| String::from(*x)),
    );
    println!("{}", fst);
    println!("==============================");
    let a = serialise(&fst).unwrap();
    println!("{:?}", a);
    println!("==============================");
    let b: VecFst<TropicalWeight<f32>> = deserialise(&a).unwrap();
    println!("{}", b);
    println!("==============================");
    let c = deserialise_wrapper(&a).unwrap();
    println!("{:?}", c);
}
