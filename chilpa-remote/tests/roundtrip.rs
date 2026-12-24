//! Every message encodes and decodes to itself, frames come out of any cutting of the bytes,
//! and no input makes the decoder panic.

mod common;

use chilpa_remote::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, ..ProptestConfig::default() })]

    #[test]
    fn message_round_trips(msg in common::message()) {
        let bytes = encode_message(&msg).unwrap();
        prop_assert!(bytes.len() <= MAX_FRAME);
        prop_assert_eq!(decode_message(&bytes).unwrap(), msg);
    }

    #[test]
    fn frame_round_trips_through_a_reader(msgs in proptest::collection::vec(common::message(), 1..6)) {
        let mut wire = Vec::new();
        for m in &msgs { write_frame(&mut wire, m).unwrap(); }
        let mut r = &wire[..];
        for m in &msgs { prop_assert_eq!(&read_frame(&mut r).unwrap().unwrap(), m); }
        prop_assert!(read_frame(&mut r).unwrap().is_none());
    }

    #[test]
    fn decoder_is_independent_of_the_cutting(
        msgs in proptest::collection::vec(common::message(), 1..5),
        cuts in proptest::collection::vec(1usize..64, 1..40),
    ) {
        let mut wire = Vec::new();
        for m in &msgs { wire.extend(encode_frame(m).unwrap()); }
        let mut d = FrameDecoder::new();
        let mut got = Vec::new();
        let (mut at, mut i) = (0, 0);
        while at < wire.len() {
            let n = cuts[i % cuts.len()].min(wire.len() - at);
            d.push(&wire[at..at + n]);
            at += n; i += 1;
            while let Some(m) = d.next_message().unwrap() { got.push(m); }
        }
        prop_assert_eq!(got, msgs);
        prop_assert_eq!(d.pending(), 0);
    }

    #[test]
    fn any_bytes_are_a_message_or_an_error(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        let _ = decode_message(&bytes);
        let mut d = FrameDecoder::new();
        d.push(&bytes);
        while let Ok(Some(_)) = d.next_message() {}
    }

    #[test]
    fn a_cut_frame_is_incomplete_never_a_message(msg in common::message(), cut in 0usize..1000) {
        let wire = encode_frame(&msg).unwrap();
        let cut = cut % wire.len();
        let mut d = FrameDecoder::new();
        d.push(&wire[..cut]);
        prop_assert_eq!(d.next_message().unwrap(), None);
        let mut r = &wire[..cut];
        match read_frame(&mut r) {
            Ok(None) => prop_assert_eq!(cut, 0),
            Err(Error::Truncated) => {}
            other => prop_assert!(false, "{:?}", other),
        }
    }

    #[test]
    fn same_major_negotiates_the_lower_minor(major in any::<u16>(), a in any::<u16>(), b in any::<u16>(), other in any::<u16>()) {
        let (x, y) = (Version { major, minor: a }, Version { major, minor: b });
        let v = x.negotiate(y).unwrap();
        prop_assert_eq!(v, y.negotiate(x).unwrap());
        prop_assert_eq!(v, Version { major, minor: a.min(b) });
        if other != major {
            let far = Version { major: other, minor: b };
            prop_assert!(x.negotiate(far).is_err());
        }
    }
}
