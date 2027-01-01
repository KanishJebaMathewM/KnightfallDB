use std::{error::Error, time::Instant};

use knightfall_codec::{
    CodecContext, CodecLimits, decode_binary, decode_chunk, encode_binary, encode_chunk,
    parse_frame, serialize_frame,
};

fn measure(dataset: &str, payload: &[u8], limits: &CodecLimits) -> Result<(), Box<dyn Error>> {
    let context = CodecContext::v1(payload.len());
    let start = Instant::now();
    let chunk = encode_chunk(payload, limits)?;
    let encode = start.elapsed();
    let start = Instant::now();
    let frame = serialize_frame(&chunk, limits)?;
    let serialize = start.elapsed();
    let start = Instant::now();
    let parsed = parse_frame(&frame, &context, limits)?;
    let parse = start.elapsed();
    let start = Instant::now();
    let recovered = decode_chunk(&parsed, limits)?;
    let decode = start.elapsed();
    assert_eq!(recovered, payload);
    assert_eq!(parsed, chunk);

    let start = Instant::now();
    let direct_frame = encode_binary(payload, limits)?;
    let direct_recovered = decode_binary(&direct_frame, &context, limits)?;
    let end_to_end = start.elapsed();
    assert_eq!(direct_frame, frame);
    assert_eq!(direct_recovered, payload);

    let games = chunk.games.len();
    let moves: usize = chunk.games.iter().map(Vec::len).sum();
    let overhead = 4 + 2 * games;
    assert_eq!(frame.len(), overhead + 2 * moves);
    println!(
        "{dataset},{},{},{games},{moves},{overhead},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.0}",
        payload.len(),
        frame.len(),
        (payload.len() * 8) as f64 / moves as f64,
        payload.len() as f64 / games as f64,
        encode.as_secs_f64() * 1000.0,
        serialize.as_secs_f64() * 1000.0,
        parse.as_secs_f64() * 1000.0,
        decode.as_secs_f64() * 1000.0,
        end_to_end.as_secs_f64() * 1000.0,
        payload.len() as f64 / end_to_end.as_secs_f64(),
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let limits = CodecLimits::default();
    println!(
        "dataset,input_bytes,frame_bytes,games,plies,overhead_bytes,bits_per_ply,bytes_per_game,encode_ms,serialize_ms,parse_ms,decode_ms,round_trip_ms,round_trip_Bps"
    );
    for size in [1, 100, 1024, 10 * 1024, 100 * 1024, 1024 * 1024] {
        measure("zeros", &vec![0; size], &limits)?;
        let mut state: u32 = 0x4b46_3143;
        let random: Vec<_> = (0..size)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state as u8
            })
            .collect();
        measure("xorshift32", &random, &limits)?;
    }
    let empty = encode_binary(&[], &limits)?;
    assert_eq!(empty, [0; 4]);
    assert!(decode_binary(&empty, &CodecContext::v1(0), &limits)?.is_empty());
    eprintln!("Empty payload: 4 frame bytes; amplification undefined");
    Ok(())
}
