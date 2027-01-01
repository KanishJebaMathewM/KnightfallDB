#![no_main]

use knightfall_codec::{CodecContext, encode_chunk, pack_move_word};
use knightfall_codec_fuzz::{admitted, limits, verify};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&[cut, boundary], input)) = data.split_first_chunk::<2>() else {
        return;
    };
    let limits = limits();
    let input = &input[..input.len().min(limits.max_input_bytes)];
    let Some(mut chunk) = admitted(encode_chunk(input, &limits)) else {
        return;
    };
    if chunk.games.is_empty() {
        return;
    }
    let index = usize::from(boundary) % chunk.games.len();
    let split = usize::from(cut) % (chunk.games[index].len() + 1);
    let next = chunk.games[index].split_off(split);
    chunk.games.insert(index + 1, next);
    let mut frame = (chunk.games.len() as u32).to_le_bytes().to_vec();
    for game in chunk.games {
        frame.extend((game.len() as u16).to_le_bytes());
        for mv in game {
            frame.extend(pack_move_word(mv).to_le_bytes());
        }
    }
    verify(&frame, &CodecContext::v1(input.len()), &limits);
});
