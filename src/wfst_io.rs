// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.

//! This module implements a wrapper and utilities for simplifying IO
//! of different supported types.
use std::any::TypeId;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::Debug;
use std::io::BufRead;
use std::str::FromStr;

extern crate serde;
use self::serde::de::DeserializeOwned;
use self::serde::{Deserialize, Serialize};
extern crate bincode;
use super::MutableFst;
use super::semiring::float::Float;
use super::semiring::floatweight::FloatWeight;

#[derive(Debug)]
pub struct IOError {
    pub message: String,
}

impl<T: Error> From<T> for IOError {
    fn from(e: T) -> IOError {
        IOError {
            message: format!("Format error: {}", e),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IOWrapper {
    pub tid: String,
    pub data: Vec<u8>,
}

pub fn serialise<T: Serialize + 'static>(d: &T) -> Result<Vec<u8>, IOError> {
    let wrapped = IOWrapper {
        tid: format!("{:?}", TypeId::of::<T>()),
        data: encode(d)?,
    };
    encode(&wrapped)
}

pub fn deserialise_wrapper(d: &Vec<u8>) -> Result<IOWrapper, IOError> {
    decode(d)
}

pub fn deserialise<T: DeserializeOwned + 'static>(d: &Vec<u8>) -> Result<T, IOError> {
    let wrapped: IOWrapper = decode(d)?;

    if wrapped.tid == format!("{:?}", TypeId::of::<T>()) {
        decode(&wrapped.data)
    } else {
        Err(IOError {
            message: format!("IO error: wrong type"),
        })
    }
}

pub fn encode<T: Serialize>(d: &T) -> Result<Vec<u8>, IOError> {
    Ok(bincode::serde::encode_to_vec(
        d,
        bincode::config::standard(),
    )?)
}

pub fn decode<T: DeserializeOwned>(d: &[u8]) -> Result<T, IOError> {
    let (value, _) = bincode::serde::decode_from_slice(d, bincode::config::standard())?;
    Ok(value)
}

/// Reads an FST in the AT&T FSM text format.
///
/// If a symbol table is provided, labels are looked up in that table;
/// otherwise labels must be integers.
pub fn from_fsm_format<T, W, F, R>(
    mut fst: F,
    reader: R,
    isyms: Option<&HashMap<String, usize>>,
    osyms: Option<&HashMap<String, usize>>,
) -> Result<F, IOError>
where
    T: Float<T> + FromStr,
    T::Err: Error + Debug,
    W: FloatWeight<T>,
    F: MutableFst<W>,
    R: BufRead,
{
    let mut start_state = None;
    let mut max_state = 0;
    let mut arcs = Vec::new();
    let mut final_states = HashMap::new();

    for line in reader.lines() {
        let line = line?;
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.is_empty() {
            return Err(IOError {
                message: "Format error: wrong number of fields".to_owned(),
            });
        }

        match fields.len() {
            1 | 2 => {
                let state: usize = fields[0].parse()?;
                let weight = if fields.len() == 1 {
                    W::one()
                } else {
                    W::new(Some(fields[1].parse()?))
                };
                max_state = max_state.max(state);
                final_states.insert(state, weight);
                start_state.get_or_insert(state);
            }
            4 | 5 => {
                let source: usize = fields[0].parse()?;
                let target: usize = fields[1].parse()?;
                let ilabel = parse_label(fields[2], isyms)?;
                let olabel = parse_label(fields[3], osyms)?;
                let weight = if fields.len() == 4 {
                    W::one()
                } else {
                    W::new(Some(fields[4].parse()?))
                };
                max_state = max_state.max(source).max(target);
                start_state.get_or_insert(source);
                arcs.push((source, target, ilabel, olabel, weight));
            }
            _ => {
                return Err(IOError {
                    message: "Format error: wrong number of fields".to_owned(),
                });
            }
        }
    }

    let start_state = start_state.ok_or_else(|| IOError {
        message: "Format error: input contains no states".to_owned(),
    })?;
    for state in 0..=max_state {
        fst.add_state(final_states.remove(&state).unwrap_or_else(W::zero));
    }
    fst.set_start(start_state);
    for (source, target, ilabel, olabel, weight) in arcs {
        fst.add_arc(source, target, ilabel, olabel, weight);
    }
    Ok(fst)
}

fn parse_label(label: &str, symbols: Option<&HashMap<String, usize>>) -> Result<usize, IOError> {
    match symbols {
        Some(symbols) => symbols.get(label).copied().ok_or_else(|| IOError {
            message: format!("Input error: symbol table does not contain '{label}'"),
        }),
        None => Ok(label.parse()?),
    }
}

#[macro_export]
macro_rules! wfstio_autodeserialise_apply {
    ($buf:ident, $fst:ident, $e:expr) => {
        //expression -> Result<(), IOError>
        match wfst::wfst_io::deserialise_wrapper(&$buf) {
            Ok(w) => {
                if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f64>,
                            >,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f64>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<wfst::semiring::floatweight::LogWeight<f64>>,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::LogWeight<f64>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<wfst::semiring::floatweight::MinmaxWeight<f64>>,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::MinmaxWeight<f64>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f32>,
                            >,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f32>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<wfst::semiring::floatweight::LogWeight<f32>>,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::LogWeight<f32>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<wfst::semiring::floatweight::MinmaxWeight<f32>>,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::MinmaxWeight<f32>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else {
                    Err(IOError {
                        message: format!("IO error: Fst type not recognised"),
                    })
                }
            }
            Err(e) => Err(IOError { message: e.message }),
        }
    };
}

#[macro_export]
macro_rules! wfstio_autodeserialise_apply_naturalless {
    ($buf:ident, $fst:ident, $e:expr) => {
        //expression -> Result<(), IOError>
        match wfst::wfst_io::deserialise_wrapper(&$buf) {
            Ok(w) => {
                if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f64>,
                            >,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f64>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<wfst::semiring::floatweight::MinmaxWeight<f64>>,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::MinmaxWeight<f64>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f32>,
                            >,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::TropicalWeight<f32>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else if w.tid
                    == format!(
                        "{:?}",
                        TypeId::of::<
                            wfst::wfst_vec::VecFst<wfst::semiring::floatweight::MinmaxWeight<f32>>,
                        >()
                    )
                {
                    match wfst::wfst_io::decode(&w.data) {
                        Ok(f) => {
                            let $fst: wfst::wfst_vec::VecFst<
                                wfst::semiring::floatweight::MinmaxWeight<f32>,
                            > = f;
                            $e
                        }
                        Err(e) => Err(IOError {
                            message: format!("{:?}", e),
                        }),
                    }
                } else {
                    Err(IOError {
                        message: format!("IO error: Fst type not recognised"),
                    })
                }
            }
            Err(e) => Err(IOError { message: e.message }),
        }
    };
}
