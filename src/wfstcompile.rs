extern crate argparse;
use argparse::{ArgumentParser, StoreOption, StoreTrue};

extern crate wfst;
use wfst::MutableFst;
use wfst::semiring::float::Float;
use wfst::semiring::floatweight::{FloatWeight, LogWeight, MinmaxWeight, TropicalWeight};
use wfst::wfst_vec::VecFst;

use wfst::wfst_io::{IOError, from_fsm_format, serialise};

use std::collections::HashMap;
use std::error::Error;
use std::fmt::Debug;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::exit;
use std::str::FromStr;

extern crate serde;
use serde::Serialize;
use serde::de::DeserializeOwned;

const EXCODE_BADINPUT: i32 = 2;

//DEMIT TODO: Remove duplication
fn load_symtab(symfn: String) -> Result<Vec<String>, IOError> {
    //Slurp lines to parsed fields (DEMITMEM)
    let mut fh = File::open(symfn)?;
    let mut s = String::new();
    fh.read_to_string(&mut s)?;
    let mut entries = Vec::new();
    let mut n: usize = 0;
    for line in s.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 2 {
            return Err(IOError {
                message: format!("Format error: wrong number of fields"),
            });
        }
        let entry = (fields[1].parse::<usize>()?, String::from(fields[0]));
        if entry.0 > n {
            n = entry.0;
        }
        entries.push(entry)
    }
    let mut syms = Vec::with_capacity(n + 1);
    for _ in 0..n + 1 {
        syms.push(String::new());
    }
    for entry in entries {
        syms[entry.0] = entry.1;
    }
    Ok(syms)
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
        match load_symtab(tempfn) {
            Ok(syms) => {
                if insym {
                    fst.set_isyms(syms.clone());
                } else {
                    fst.set_osyms(syms.clone());
                }
                let symtab: HashMap<String, usize> =
                    syms.into_iter().enumerate().map(|x| (x.1, x.0)).collect();
                if mapsyms { Ok(Some(symtab)) } else { Ok(None) }
            }
            Err(e) => Err(IOError { message: e.message }),
        }
    } else {
        if mapsyms {
            Err(IOError {
                message: format!(
                    "CLI Option error: cannot map input symbols without specifying a table file"
                ),
            })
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
    F: MutableFst<W>,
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

fn output<T: Serialize + DeserializeOwned + Debug + 'static>(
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
            io::stdout().write(&*encoded).ok();
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn main() {
    //Setup defaults and parse args
    let mut p64 = false;
    let mut wtype: Option<usize> = None;
    let mut mapisyms = false;
    let mut maposyms = false;
    let mut isymfn: Option<String> = None;
    let mut osymfn: Option<String> = None;
    {
        // this block limits scope of borrows by ap.refer() method
        let mut ap = ArgumentParser::new();
        ap.set_description("Creates native FSTs from simple text format.");
        ap.refer(&mut isymfn).add_option(
            &["-i", "--isymfn"],
            StoreOption,
            "Input-label symbol table filename",
        );
        ap.refer(&mut osymfn).add_option(
            &["-o", "--osymfn"],
            StoreOption,
            "Output-label symbol table filename",
        );
        ap.refer(&mut wtype)
            .add_option(&["-w", "--wtype"], StoreOption, "Select the weight type (semiring) from (0: Tropical, 1: Log, 2: Minmax -- default is 0)");
        ap.refer(&mut mapisyms).add_option(
            &["-I", "--strsin"],
            StoreTrue,
            "Map input symbols using symbol table (default is to read integer symbols)",
        );
        ap.refer(&mut maposyms).add_option(
            &["-O", "--strsout"],
            StoreTrue,
            "Map output symbols using symbol table (default is to read integer symbols)",
        );
        ap.refer(&mut p64).add_option(
            &["-p", "--precision"],
            StoreTrue,
            "Use 64-bit precision for weights (default is 32-bit)",
        );
        ap.parse_args_or_exit();
    }

    let semiring = wtype.unwrap_or(0);
    match if p64 {
        match semiring {
            0 => output(input(
                VecFst::<TropicalWeight<f64>>::new(),
                isymfn,
                osymfn,
                mapisyms,
                maposyms,
            )),
            1 => output(input(
                VecFst::<LogWeight<f64>>::new(),
                isymfn,
                osymfn,
                mapisyms,
                maposyms,
            )),
            2 => output(input(
                VecFst::<MinmaxWeight<f64>>::new(),
                isymfn,
                osymfn,
                mapisyms,
                maposyms,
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
                isymfn,
                osymfn,
                mapisyms,
                maposyms,
            )),
            1 => output(input(
                VecFst::<LogWeight<f32>>::new(),
                isymfn,
                osymfn,
                mapisyms,
                maposyms,
            )),
            2 => output(input(
                VecFst::<MinmaxWeight<f32>>::new(),
                isymfn,
                osymfn,
                mapisyms,
                maposyms,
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
