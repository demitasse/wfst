use std::io::Cursor;

use wfst::ExpandedFst;
use wfst::Fst;
use wfst::MutableFst;
use wfst::StateId;
use wfst::semiring::Weight;
use wfst::semiring::floatweight::{LogWeight, TropicalWeight};
use wfst::wfst_io::{
    FORMAT_VERSION, decode, deserialise, deserialise_wrapper, from_fsm_format, serialise,
};
use wfst::wfst_vec::VecFst;

type TestWeight = TropicalWeight<f32>;
type TestFst = VecFst<TestWeight>;

fn parse(input: &str) -> Result<TestFst, wfst::wfst_io::IOError> {
    from_fsm_format(TestFst::new(), Cursor::new(input), None, None)
}

#[test]
fn stable_serialization_roundtrips_and_checks_type_and_signature() {
    let mut fst = TestFst::new();
    let start = fst.add_state(TestWeight::zero());
    let final_state = fst.add_state(TestWeight::one());
    fst.set_start(start).unwrap();
    fst.add_arc(start, final_state, 1, 1, TestWeight::one())
        .unwrap();

    let bytes = serialise(&fst).expect("serialize FST");
    let wrapper = deserialise_wrapper(&bytes).expect("decode wrapper");
    assert_eq!(wrapper.format_version, FORMAT_VERSION);
    assert_eq!(wrapper.type_tag, "wfst.vecfst.v1/wfst.weight.tropical.32");
    let decoded: TestFst = deserialise(&bytes).expect("deserialize FST");
    assert_eq!(decoded.get_numstates(), 2);
    assert!(decoded.is_final(StateId::new(1)).unwrap());
    assert!(
        deserialise::<VecFst<LogWeight<f32>>>(&bytes).is_err(),
        "decoding must reject a mismatched stable type tag"
    );

    let mut invalid_signature = bytes;
    invalid_signature[0] ^= 0xff;
    assert!(deserialise_wrapper(&invalid_signature).is_err());
}

#[test]
fn raw_decode_rejects_trailing_bytes() {
    let mut bytes = wfst::wfst_io::encode(&42_u32).expect("encode integer");
    bytes.push(0);
    assert!(decode::<u32>(&bytes).is_err());
}

#[test]
fn text_parser_ignores_blank_lines_and_compacts_sparse_state_ids() {
    let fst = parse("\n0 1 1 1\n\n1\n").expect("parse blank lines");
    assert_eq!(fst.get_numstates(), 2);
    assert!(fst.is_final(StateId::new(1)).unwrap());

    let sparse = parse("90000000 90000001 1 1\n90000001\n")
        .expect("sparse external state IDs should be compacted");
    assert_eq!(sparse.get_numstates(), 2);
    assert_eq!(sparse.get_start(), Some(StateId::new(0)));
}

#[test]
fn text_parser_requires_an_empty_destination_fst() {
    let mut existing = TestFst::new();
    existing.add_state(TestWeight::zero());
    let result = from_fsm_format::<f32, _, _, _>(existing, Cursor::new("0\n"), None, None);
    assert!(result.is_err());
}
