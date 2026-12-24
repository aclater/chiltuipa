//! Cover pieces: the text of a piece and its numbers are checked before anything is decoded to
//! pictures. Any bytes as the data of a piece give a message or an error.
#![no_main]

use chilpa_remote::decode_message;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&part, rest)) = data.split_first() else { return };
    let Some((&of, rest)) = rest.split_first() else { return };
    let text: String = rest.iter().map(|&b| char::from(b & 0x7f)).filter(|c| !matches!(c, '"' | '\\') && !c.is_control()).collect();
    let json = format!(r#"{{"type":"cover_chunk","req":1,"part":{part},"of":{of},"mime":"image/png","data_b64":"{text}"}}"#);
    let _ = decode_message(json.as_bytes());
});
