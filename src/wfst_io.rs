// Author: Daniel van Niekerk <dvn.demitasse@gmail.com>
//
// Copyright 2016 The Department of Arts and Culture of the Government
// of South Africa
//
// See the "LICENCE" file for information on usage and redistribution
// of this file.

//! Serialization and AT&T FSM text-format utilities.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::num::ParseIntError;
use std::path::Path;
use std::str::FromStr;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::semiring::Weight;
use super::semiring::float::Float;
use super::semiring::floatweight::{FloatWeight, LogWeight, MinmaxWeight, TropicalWeight};
use super::wfst_vec::VecFst;
use super::{ExpandedFst, FstError, MutableFst, StateId};

/// Current version of the binary serialization envelope.
pub const FORMAT_VERSION: u16 = 1;
const FORMAT_MAGIC: [u8; 4] = *b"WFST";

/// An error encountered while reading, writing, or validating FST data.
#[derive(Debug)]
pub struct IOError {
    pub message: String,
}

impl IOError {
    /// Creates an I/O-format error with the supplied message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    fn from_error(error: impl Error) -> Self {
        Self::new(format!("Format error: {error}"))
    }
}

impl fmt::Display for IOError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for IOError {}

impl From<std::io::Error> for IOError {
    fn from(error: std::io::Error) -> Self {
        Self::from_error(error)
    }
}

impl From<ParseIntError> for IOError {
    fn from(error: ParseIntError) -> Self {
        Self::from_error(error)
    }
}

impl From<FstError> for IOError {
    fn from(error: FstError) -> Self {
        Self::from_error(error)
    }
}

/// The decoded outer envelope of a versioned WFST serialization.
#[derive(Debug, Serialize, Deserialize)]
pub struct IOWrapper {
    magic: [u8; 4],
    pub format_version: u16,
    pub type_tag: String,
    pub data: Vec<u8>,
}

/// Assigns an explicit, stable wire-format identifier to a serialized type.
///
/// Implementations should return a unique identifier that does not change
/// between compatible releases. A type tag identifies the data schema; it
/// does not itself provide schema migration.
pub trait StableTypeTag {
    fn stable_type_tag() -> String;
}

impl<T: Float<T>> StableTypeTag for TropicalWeight<T> {
    fn stable_type_tag() -> String {
        format!("wfst.weight.tropical.{}", T::get_precision())
    }
}

impl<T: Float<T>> StableTypeTag for LogWeight<T> {
    fn stable_type_tag() -> String {
        format!("wfst.weight.log.{}", T::get_precision())
    }
}

impl<T: Float<T>> StableTypeTag for MinmaxWeight<T> {
    fn stable_type_tag() -> String {
        format!("wfst.weight.minmax.{}", T::get_precision())
    }
}

impl<W: Weight + StableTypeTag> StableTypeTag for VecFst<W> {
    fn stable_type_tag() -> String {
        format!("wfst.vecfst.v1/{}", W::stable_type_tag())
    }
}

/// Serializes a value in the versioned WFST envelope.
///
/// The type must implement [`StableTypeTag`]. The resulting bytes include a
/// signature, format version, type tag, and encoded value.
pub fn serialise<T: Serialize + StableTypeTag>(value: &T) -> Result<Vec<u8>, IOError> {
    let wrapper = IOWrapper {
        magic: FORMAT_MAGIC,
        format_version: FORMAT_VERSION,
        type_tag: T::stable_type_tag(),
        data: encode(value)?,
    };
    encode(&wrapper)
}

/// Decodes and validates the serialization envelope without decoding its payload.
pub fn deserialise_wrapper(data: &[u8]) -> Result<IOWrapper, IOError> {
    let wrapper: IOWrapper = decode(data)?;
    if wrapper.magic != FORMAT_MAGIC {
        return Err(IOError::new("IO error: invalid WFST file signature"));
    }
    if wrapper.format_version != FORMAT_VERSION {
        return Err(IOError::new(format!(
            "IO error: unsupported format version {}",
            wrapper.format_version
        )));
    }
    Ok(wrapper)
}

/// Deserializes a value after checking its signature, version, and stable type tag.
pub fn deserialise<T: DeserializeOwned + StableTypeTag>(data: &[u8]) -> Result<T, IOError> {
    let wrapper = deserialise_wrapper(data)?;
    let expected_tag = T::stable_type_tag();
    if wrapper.type_tag != expected_tag {
        return Err(IOError::new(format!(
            "IO error: expected type '{expected_tag}', found '{}'",
            wrapper.type_tag
        )));
    }
    decode(&wrapper.data)
}

/// Encodes a value with bincode's standard configuration.
///
/// This low-level helper does not add the WFST signature, version, or type
/// tag. Use [`serialise`] when writing a complete versioned FST file.
pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, IOError> {
    bincode::serde::encode_to_vec(value, bincode::config::standard()).map_err(IOError::from_error)
}

/// Decodes a value and rejects any trailing bytes.
///
/// This low-level helper does not validate a WFST envelope or type tag.
pub fn decode<T: DeserializeOwned>(data: &[u8]) -> Result<T, IOError> {
    let (value, consumed) = bincode::serde::decode_from_slice(data, bincode::config::standard())
        .map_err(IOError::from_error)?;
    if consumed != data.len() {
        return Err(IOError::new(
            "Format error: trailing bytes after serialized value",
        ));
    }
    Ok(value)
}

/// Reads an FST in the AT&T FSM text format.
///
/// If a symbol table is provided, labels are looked up in that table;
/// otherwise labels must be integers.
///
/// The destination FST must be empty. Sparse external state IDs are compacted
/// into contiguous IDs, and the first state mentioned becomes the start state.
pub fn from_fsm_format<T, W, F, R>(
    mut fst: F,
    reader: R,
    isyms: Option<&HashMap<String, usize>>,
    osyms: Option<&HashMap<String, usize>>,
) -> Result<F, IOError>
where
    T: Float<T> + FromStr,
    T::Err: Error,
    W: FloatWeight<T>,
    F: ExpandedFst<W> + MutableFst<W>,
    R: BufRead,
{
    if fst.get_numstates() != 0 {
        return Err(IOError::new("Format error: destination FST must be empty"));
    }

    let mut start_state = None;
    let mut mentioned_states = HashSet::new();
    let mut arcs = Vec::new();
    let mut final_states = HashMap::new();

    for line in reader.lines() {
        let line = line?;
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.is_empty() {
            continue;
        }

        match fields.len() {
            1 | 2 => {
                let state: usize = fields[0].parse()?;
                let weight = if fields.len() == 1 {
                    W::one()
                } else {
                    W::new(Some(fields[1].parse().map_err(IOError::from_error)?))
                };
                mentioned_states.insert(state);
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
                    W::new(Some(fields[4].parse().map_err(IOError::from_error)?))
                };
                mentioned_states.insert(source);
                mentioned_states.insert(target);
                start_state.get_or_insert(source);
                arcs.push((source, target, ilabel, olabel, weight));
            }
            _ => return Err(IOError::new("Format error: wrong number of fields")),
        }
    }

    let start_state =
        start_state.ok_or_else(|| IOError::new("Format error: input contains no states"))?;
    let mut state_ids = mentioned_states.into_iter().collect::<Vec<_>>();
    state_ids.sort_unstable();
    let state_map = state_ids
        .iter()
        .copied()
        .enumerate()
        .map(|(index, external_id)| (external_id, StateId::new(index)))
        .collect::<HashMap<_, _>>();
    for &state in &state_ids {
        fst.add_state(final_states.remove(&state).unwrap_or_else(W::zero));
    }
    fst.set_start(state_map[&start_state])?;
    for (source, target, ilabel, olabel, weight) in arcs {
        fst.add_arc(
            state_map[&source],
            state_map[&target],
            ilabel,
            olabel,
            weight,
        )?;
    }
    Ok(fst)
}

fn parse_label(label: &str, symbols: Option<&HashMap<String, usize>>) -> Result<usize, IOError> {
    match symbols {
        Some(symbols) => symbols
            .get(label)
            .copied()
            .ok_or_else(|| IOError::new(format!("Input error: symbol table lacks '{label}'"))),
        None => Ok(label.parse()?),
    }
}

/// Loads a contiguous symbol table from an OpenFst-style text file.
///
/// Each non-empty line must contain a symbol and a numeric index, starting at
/// zero with no gaps or duplicate indices.
pub fn load_symbol_table(path: impl AsRef<Path>) -> Result<Vec<String>, IOError> {
    let file = File::open(path)?;
    let mut entries = HashMap::new();
    let mut max_index = None;
    for line in BufReader::new(file).lines() {
        let line = line?;
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.is_empty() {
            continue;
        }
        if fields.len() != 2 {
            return Err(IOError::new("Format error: wrong number of symbol fields"));
        }
        let index = fields[1].parse::<usize>()?;
        if entries.insert(index, fields[0].to_owned()).is_some() {
            return Err(IOError::new(format!(
                "Format error: duplicate symbol index {index}"
            )));
        }
        max_index = Some(max_index.map_or(index, |max: usize| max.max(index)));
    }

    let Some(max_index) = max_index else {
        return Ok(Vec::new());
    };
    let symbol_count = max_index
        .checked_add(1)
        .ok_or_else(|| IOError::new("Format error: symbol index is too large"))?;
    if entries.len() != symbol_count {
        return Err(IOError::new(
            "Format error: symbol indices must be contiguous starting at zero",
        ));
    }
    let mut symbols = vec![String::new(); symbol_count];
    for (index, symbol) in entries {
        symbols[index] = symbol;
    }
    Ok(symbols)
}

/// Writes symbols to an OpenFst-style text file with their numeric indices.
pub fn save_symbol_table(
    path: impl AsRef<Path>,
    symbols: impl IntoIterator<Item = String>,
) -> Result<(), IOError> {
    let mut file = File::create(path)?;
    for (index, symbol) in symbols.into_iter().enumerate() {
        writeln!(file, "{symbol}\t{index}")?;
    }
    Ok(())
}

#[macro_export]
macro_rules! wfstio_autodeserialise_apply {
    ($buf:ident, $fst:ident, $e:expr) => {
        match $crate::wfst_io::deserialise_wrapper(&$buf) {
            Err(error) => Err(error),
            Ok(wrapper) => match wrapper.type_tag.as_str() {
                "wfst.vecfst.v1/wfst.weight.tropical.64" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<
                            $crate::semiring::floatweight::TropicalWeight<f64>,
                        >,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.log.64" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<$crate::semiring::floatweight::LogWeight<f64>>,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.minmax.64" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<$crate::semiring::floatweight::MinmaxWeight<f64>>,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.tropical.32" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<
                            $crate::semiring::floatweight::TropicalWeight<f32>,
                        >,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.log.32" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<$crate::semiring::floatweight::LogWeight<f32>>,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.minmax.32" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<$crate::semiring::floatweight::MinmaxWeight<f32>>,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                _ => Err($crate::wfst_io::IOError::new(format!(
                    "IO error: unsupported FST type '{}'",
                    wrapper.type_tag
                ))),
            },
        }
    };
}

#[macro_export]
macro_rules! wfstio_autodeserialise_apply_naturalless {
    ($buf:ident, $fst:ident, $e:expr) => {
        match $crate::wfst_io::deserialise_wrapper(&$buf) {
            Err(error) => Err(error),
            Ok(wrapper) => match wrapper.type_tag.as_str() {
                "wfst.vecfst.v1/wfst.weight.tropical.64" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<
                            $crate::semiring::floatweight::TropicalWeight<f64>,
                        >,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.minmax.64" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<$crate::semiring::floatweight::MinmaxWeight<f64>>,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.tropical.32" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<
                            $crate::semiring::floatweight::TropicalWeight<f32>,
                        >,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                "wfst.vecfst.v1/wfst.weight.minmax.32" => {
                    match $crate::wfst_io::decode::<
                        $crate::wfst_vec::VecFst<$crate::semiring::floatweight::MinmaxWeight<f32>>,
                    >(&wrapper.data)
                    {
                        Ok($fst) => $e,
                        Err(error) => Err(error),
                    }
                }
                _ => Err($crate::wfst_io::IOError::new(format!(
                    "IO error: unsupported FST type '{}'",
                    wrapper.type_tag
                ))),
            },
        }
    };
}
