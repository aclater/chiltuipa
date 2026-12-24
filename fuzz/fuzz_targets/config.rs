//! The config file: any text is read, and what is written is read back.
#![no_main]

use chiltuipa::config::Config;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let config = Config::parse(&String::from_utf8_lossy(data));
    assert_eq!(Config::parse(&config.write()), config);
});
