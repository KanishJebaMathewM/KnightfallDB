#![no_main]

use knightfall_codec::{CodecContext, pack_move_word, unpack_move_word};
use knightfall_codec_fuzz::{limits, verify};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&size, words)) = data.split_first() else {
        return;
    };
    let words = words.chunks_exact(2).take(256);
    let mut frame = vec![1, 0, 0, 0];
    frame.extend((words.len() as u16).to_le_bytes());
    for pair in words {
        let word = u16::from_le_bytes([pair[0], pair[1]]) % (5 * 4096);
        frame.extend(pack_move_word(unpack_move_word(word).unwrap()).to_le_bytes());
    }
    verify(&frame, &CodecContext::v1(usize::from(size)), &limits());
});
