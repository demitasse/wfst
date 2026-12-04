use clap::Parser;

extern crate wfst;
use wfst::semiring::float::Float;
use wfst::semiring::floatweight::{FloatWeight, LogWeight, MinmaxWeight, TropicalWeight};
use wfst::wfst_vec::VecFst;
use wfst::{ExpandedFst, MutableFst};

use wfst::wfst_io::{IOError, StableTypeTag, from_fsm_format, load_symbol_table, serialise};

use std::collections::HashMap;
use std::error::Error;
use std::fmt::Debug;
use std::io::{self, Write};
use std::process::exit;
use std::str::FromStr;

extern crate serde;
use serde::Serialize;
use serde::de::DeserializeOwned;

const EXCODE_BADINPUT: i32 = 2;

#[derive(Debug, Parser)]
#[command(about = "Creates native FSTs from simple text format.")]
struct Args {
    #[arg(
        short = 'i',
        long = "isymfn",
        help = "Input-label symbol table filename"
    )]
    isymfn: Option<String>,
    #[arg(
        short = 'o',
        long = "osymfn",
        help = "Output-label symbol table filename"
    )]
    osymfn: Option<String>,
    #[arg(
        short = 'w',
        long = "wtype",
        help = "Weight type: 0 tropical, 1 log, 2 minmax"
    )]
    wtype: Option<usize>,
    #[arg(
        short = 'I',
        long = "strsin",
        help = "Map input labels using the input symbol table"
    )]
    mapisyms: bool,
    #[arg(
        short = 'O',
        long = "strsout",
        help = "Map output labels using the output symbol table"
    )]
    maposyms: bool,
    #[arg(short = 'p', long = "precision", help = "Use 64-bit weight precision")]
    p64: bool,
}

fn load_set_syms<T, W, F>(
    symfn: Option<String>,
    fst: &mut F,
    mapsyms: bool,
    insym: bool,
) -> Result<Option<HashMap<String, usize>>, IOError>
where
    T: Float<T>,
    W: FloatWeight<T>,
    F: MutableFst<W>,
{
    if let Some(tempfn) = symfn {
        let syms = load_symbol_table(tempfn)?;
        if insym {
            fst.set_isyms(syms.clone());
        } else {
            fst.set_osyms(syms.clone());
        }
        let symtab = syms
            .into_iter()
            .enumerate()
            .map(|(index, symbol)| (symbol, index))
            .collect::<HashMap<_, _>>();
        if mapsyms { Ok(Some(symtab)) } else { Ok(None) }
    } else {
        if mapsyms {
            Err(IOError::new(
                "CLI Option error: cannot map input symbols without specifying a table file",
            ))
        } else {
            Ok(None)
        }
    }
}

//DEMIT TODO: This should all be moved to relevant implementations of FromStr at specific Fst and Weight implementations
fn input<T, W, F>(
    mut fst: F,
    isymfn: Option<String>,
    osymfn: Option<String>,
    mapisyms: bool,
    maposyms: bool,
) -> Result<F, IOError>
where
    T: Float<T> + FromStr,
    T::Err: Error + Debug,
    W: FloatWeight<T>,
    F: ExpandedFst<W> + MutableFst<W>,
{
    ////Possibly load/apply symbol tables
    let isymtab = load_set_syms(isymfn, &mut fst, mapisyms, true)?;
    let osymtab = load_set_syms(osymfn, &mut fst, maposyms, false)?;
    //eprintln!("{:?}", isymtab);
    //eprintln!("{:?}", osymtab);

    ////Parse input from STDIN
    let stdin = io::stdin();
    from_fsm_format(fst, stdin.lock(), isymtab.as_ref(), osymtab.as_ref())
}

fn output<T: Serialize + DeserializeOwned + Debug + StableTypeTag>(
    t: Result<T, IOError>,
) -> Result<(), IOError> {
    ////Output on STDOUT
    match t {
        Ok(tt) => {
            //eprintln!("\n{:?}\n", tt);
            //eprintln!("////////////////////////////////////////\n");
            let encoded = serialise(&tt)?;
            //////////
            //let ww: T = deserialise(&encoded)?;
            //eprintln!("{:?}\n", ww);
            //////////
            io::stdout().write_all(&encoded)?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn main() {
    let args = Args::parse();
    let semiring = args.wtype.unwrap_or(0);
    match if args.p64 {
        match semiring {
            0 => output(input(
                VecFst::<TropicalWeight<f64>>::new(),
                args.isymfn,
                args.osymfn,
                args.mapisyms,
                args.maposyms,
            )),
            1 => output(input(
                VecFst::<LogWeight<f64>>::new(),
                args.isymfn,
                args.osymfn,
                args.mapisyms,
                args.maposyms,
            )),
            2 => output(input(
                VecFst::<MinmaxWeight<f64>>::new(),
                args.isymfn,
                args.osymfn,
                args.mapisyms,
                args.maposyms,
            )),
            _ => {
                eprintln!("Invalid weight type: {:?}", semiring);
                exit(EXCODE_BADINPUT);
            }
        }
    } else {
        match semiring {
            0 => output(input(
                VecFst::<TropicalWeight<f32>>::new(),
                args.isymfn,
                args.osymfn,
                args.mapisyms,
                args.maposyms,
            )),
            1 => output(input(
                VecFst::<LogWeight<f32>>::new(),
                args.isymfn,
                args.osymfn,
                args.mapisyms,
                args.maposyms,
            )),
            2 => output(input(
                VecFst::<MinmaxWeight<f32>>::new(),
                args.isymfn,
                args.osymfn,
                args.mapisyms,
                args.maposyms,
            )),
            _ => {
                eprintln!("Invalid weight type: {:?}", semiring);
                exit(EXCODE_BADINPUT);
            }
        }
    } {
        Ok(_) => (),
        Err(e) => {
            eprintln!("{}", e.message);
            exit(EXCODE_BADINPUT);
        }
    }
}
