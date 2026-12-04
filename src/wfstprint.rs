use clap::Parser;

#[macro_use]
extern crate wfst;
use wfst::MutableFst;
use wfst::semiring::Weight;

use std::fmt::Display;
use std::io::{self, Read};
use std::process::exit;

use wfst::wfst_io::{IOError, load_symbol_table, save_symbol_table};

//needed to use `wfstio_autodeserialise_apply` macro...
extern crate bincode;

const EXCODE_BADINPUT: i32 = 2;

#[derive(Debug, Parser)]
#[command(about = "Prints a native FST in simple text format.")]
struct Args {
    #[arg(
        short = 'i',
        long = "loadisfn",
        help = "Load input symbol table from file"
    )]
    isymfn: Option<String>,
    #[arg(
        short = 'o',
        long = "loadosfn",
        help = "Load output symbol table from file"
    )]
    osymfn: Option<String>,
    #[arg(
        short = 'I',
        long = "saveisfn",
        help = "Save input symbol table to file"
    )]
    saveisymfn: Option<String>,
    #[arg(
        short = 'O',
        long = "saveosfn",
        help = "Save output symbol table to file"
    )]
    saveosymfn: Option<String>,
    #[arg(
        short = 'm',
        long = "mapsyms",
        help = "Print symbols using the loaded symbol tables"
    )]
    mapsyms: bool,
}

fn wfstprint<W: Weight, F: MutableFst<W> + Display>(
    mut fst: F,
    isyms: Option<Vec<String>>,
    osyms: Option<Vec<String>>,
    isymfn: Option<String>,
    osymfn: Option<String>,
    mapsyms: bool,
) -> Result<(), IOError> {
    if let Some(syms) = isyms {
        fst.set_isyms(syms);
    }
    if let Some(syms) = osyms {
        fst.set_osyms(syms);
    }

    if let Some(symfn) = isymfn {
        if let Some(syms) = fst.get_isyms() {
            save_symbol_table(&symfn, syms)?;
        }
    }

    if let Some(symfn) = osymfn {
        if let Some(syms) = fst.get_osyms() {
            save_symbol_table(&symfn, syms)?;
        }
    }

    if !mapsyms {
        fst.del_isyms();
        fst.del_osyms();
    }

    println!("{}", fst);
    Ok(())
}

fn main() {
    let args = Args::parse();

    //Slurp STDIN (DEMITMEM)
    let stdin = io::stdin();
    let mut handle = stdin.lock();
    let mut buffer = Vec::new();
    match handle.read_to_end(&mut buffer) {
        Ok(_) => (),
        Err(e) => {
            eprintln!("{}", e);
            exit(EXCODE_BADINPUT);
        }
    };

    //Try to load symtabs?
    let isyms = match args.isymfn {
        Some(symfn) => match load_symbol_table(&symfn) {
            Ok(syms) => Some(syms),
            Err(e) => {
                eprintln!("{}", e.message);
                exit(EXCODE_BADINPUT);
            }
        },
        None => None,
    };
    let osyms = match args.osymfn {
        Some(symfn) => match load_symbol_table(&symfn) {
            Ok(syms) => Some(syms),
            Err(e) => {
                eprintln!("{}", e.message);
                exit(EXCODE_BADINPUT);
            }
        },
        None => None,
    };

    match wfstio_autodeserialise_apply!(
        buffer,
        fst,
        wfstprint(
            fst,
            isyms,
            osyms,
            args.saveisymfn,
            args.saveosymfn,
            args.mapsyms,
        )
    ) {
        Ok(_) => (),
        Err(e) => {
            eprintln!("{}", e.message);
            exit(EXCODE_BADINPUT);
        }
    };
}
