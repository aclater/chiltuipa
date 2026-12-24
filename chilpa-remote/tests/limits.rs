//! The limits, on the way in and on the way out, and the tolerance for what a newer peer sends.

mod common;

use chilpa_remote::*;

#[test]
fn oversize_prefix_is_refused_before_any_allocation() {
    let mut d = FrameDecoder::new();
    d.push(&(MAX_FRAME as u32 + 1).to_le_bytes());
    assert_eq!(d.next_message(), Err(Error::FrameTooLarge(MAX_FRAME as u64 + 1)));
    let mut r: &[u8] = &u32::MAX.to_le_bytes();
    assert_eq!(read_frame(&mut r), Err(Error::FrameTooLarge(u32::MAX as u64)));
    // After a refusal the decoder holds nothing and stays failed.
    d.push(&[1, 2, 3]);
    assert_eq!(d.pending(), 0);
    assert!(d.next_message().is_err());
}

#[test]
fn empty_frame_is_refused() {
    let mut r: &[u8] = &[0, 0, 0, 0];
    assert_eq!(read_frame(&mut r), Err(Error::EmptyFrame));
}

#[test]
fn long_string_is_refused_both_ways() {
    let long = "x".repeat(MAX_STRING + 1);
    let msg = Message::Hello { protocol: CURRENT, build: long.clone(), client: ClientKind::Window };
    assert_eq!(encode_message(&msg), Err(Error::StringTooLong));
    let json = format!(r#"{{"type":"hello","protocol":[1,0],"build":"{long}","client":"window"}}"#);
    assert_eq!(decode_message(json.as_bytes()), Err(Error::StringTooLong));
    // Exactly at the limit is fine.
    let ok = Message::Hello { protocol: CURRENT, build: "x".repeat(MAX_STRING), client: ClientKind::Window };
    assert_eq!(decode_message(&encode_message(&ok).unwrap()).unwrap(), ok);
}

#[test]
fn long_list_is_refused_both_ways() {
    let msg = Message::Change { seq: 1, change: Change::QueueRemove { ids: vec![1; MAX_LIST + 1] } };
    assert_eq!(encode_message(&msg), Err(Error::ListTooLong));
    let ids = vec!["1"; MAX_LIST + 1].join(",");
    let json = format!(r#"{{"type":"change","seq":1,"change":{{"kind":"queue_remove","ids":[{ids}]}}}}"#);
    assert_eq!(decode_message(json.as_bytes()), Err(Error::ListTooLong));
    let ok = Message::Change { seq: 1, change: Change::QueueRemove { ids: vec![1; MAX_LIST] } };
    assert_eq!(decode_message(&encode_message(&ok).unwrap()).unwrap(), ok);
}

#[test]
fn queue_chunk_is_capped_at_the_chunk_size() {
    let items: Vec<_> = (0..message::QUEUE_CHUNK as u64 + 1).map(common::item).collect();
    assert_eq!(encode_message(&Message::QueueChunk { items }), Err(Error::ListTooLong));
}

#[test]
fn deep_nesting_is_refused_without_recursion() {
    let json = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(decode_message(json.as_bytes()), Err(Error::TooDeep));
    // Brackets inside strings do not count.
    let json = r#"{"type":"shutdown","save":true,"note":"[[[[[[[[[[[[[[[[[[[["}"#;
    assert_eq!(decode_message(json.as_bytes()), Ok(Message::Shutdown { save: true }));
}

#[test]
fn frame_above_the_cap_is_refused_on_encode() {
    // Under every list and string limit, over the frame limit: 1000 items of 1 KiB.
    let items: Vec<_> = (0..1000u64)
        .map(|id| QueueItem { title: "t".repeat(MAX_STRING), ..common::item(id) })
        .collect();
    assert!(matches!(encode_message(&Message::QueueChunk { items }), Err(Error::FrameTooLarge(_))));
}

#[test]
fn ranges_are_checked() {
    for json in [
        r#"{"type":"command","req":1,"cmd":{"cmd":"set_volume","volume":1001}}"#,
        r#"{"type":"command","req":1,"cmd":{"cmd":"query","what":{"what":"albums"},"order":"name","offset":0,"limit":501}}"#,
        r#"{"type":"command","req":1,"cmd":{"cmd":"query","what":{"what":"albums"},"order":"name","offset":0,"limit":0}}"#,
        r#"{"type":"cover_chunk","req":1,"part":1,"of":1,"mime":"image/png","data_b64":""}"#,
        r#"{"type":"cover_chunk","req":1,"part":0,"of":33,"mime":"image/png","data_b64":""}"#,
        r#"{"type":"cover_chunk","req":1,"part":0,"of":1,"mime":"image/png","data_b64":"not base64!"}"#,
    ] {
        assert!(matches!(decode_message(json.as_bytes()), Err(Error::Invalid(_))), "{json}");
    }
}

#[test]
fn cover_piece_of_256_kib_fits() {
    use base64::Engine;
    let data = base64::engine::general_purpose::STANDARD.encode(vec![7u8; message::COVER_PIECE]);
    let msg = Message::CoverChunk { req: 1, part: 0, of: 1, mime: "image/jpeg".into(), data_b64: data };
    assert_eq!(decode_message(&encode_message(&msg).unwrap()).unwrap(), msg);
    // One more piece worth of text is not.
    let big = Message::CoverChunk { req: 1, part: 0, of: 1, mime: "image/jpeg".into(), data_b64: "A".repeat(MAX_COVER_B64 + 1) };
    assert!(encode_message(&big).is_err());
}

#[test]
fn unknown_fields_commands_changes_and_messages_are_tolerated() {
    let m = decode_message(br#"{"type":"shutdown","save":false,"future":{"a":[1,2]}}"#).unwrap();
    assert_eq!(m, Message::Shutdown { save: false });
    let m = decode_message(br#"{"type":"command","req":9,"cmd":{"cmd":"teleport","where_to":"mars"}}"#).unwrap();
    assert_eq!(m, Message::Command { req: 9, cmd: Cmd::Unknown });
    let m = decode_message(br#"{"type":"change","seq":4,"change":{"kind":"lyrics","line":"x"}}"#).unwrap();
    assert_eq!(m, Message::Change { seq: 4, change: Change::Unknown });
    assert_eq!(decode_message(br#"{"type":"from_the_future","x":1}"#).unwrap(), Message::Unknown);
    let m = decode_message(br#"{"type":"done","req":2,"result":{"status":"later"}}"#).unwrap();
    assert_eq!(m, Message::Done { req: 2, result: CmdResult::Unknown });
    // A reason this build does not know is still a refusal.
    let m = decode_message(br#"{"type":"refused","reason":"tea-time","player_protocol":[2,0],"player_build":"9"}"#).unwrap();
    assert!(matches!(m, Message::Refused { reason: RefuseReason::Other, .. }));
}

#[test]
fn not_json_or_wrong_shape_is_malformed() {
    for bad in [&b"not json"[..], b"[]", b"{}", b"{\"type\":\"hello\"}", b"\xff\xfe", b"{\"type\":\"shutdown\",\"save\":1}"] {
        assert_eq!(decode_message(bad), Err(Error::Malformed), "{:?}", bad);
    }
}

#[test]
fn version_rule() {
    let a = Version { major: 1, minor: 3 };
    assert_eq!(a.negotiate(CURRENT), Ok(CURRENT));
    assert_eq!(a.negotiate(Version { major: 2, minor: 0 }), Err(Mismatch { ours: a, theirs: Version { major: 2, minor: 0 } }));
}

#[test]
fn error_texts_hold_no_data_of_the_input() {
    let e = decode_message(b"{\"type\":\"secret-path /home/x\"").unwrap_err();
    assert!(!e.to_string().contains("home"));
}
