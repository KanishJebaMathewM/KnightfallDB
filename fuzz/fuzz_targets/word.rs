#![no_main]

use knightfall_codec::{pack_move_word, unpack_move_word};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    for pair in data.chunks_exact(2) {
        let word = u16::from_le_bytes([pair[0], pair[1]]);
        let result = unpack_move_word(word);
        assert_eq!(result.is_ok(), word < 5 * 4096);
        if let Ok(mv) = result {
            assert_eq!(pack_move_word(mv), word);
        }
    }
});
