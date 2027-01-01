use std::{error::Error, fs::File, io::Read, time::Instant};

use knightfall_codec::{CodecLimits, NormalizedMove, decode_chunk, encode_chunk};

fn coordinate(mv: NormalizedMove) -> String {
    let (from, to, promotion) = mv.components();
    let mut text = String::new();
    for square in [from, to] {
        text.push(char::from(b'a' + square % 8));
        text.push(char::from(b'1' + square / 8));
    }
    if promotion != 0 {
        text.push(char::from(b" nbrq"[usize::from(promotion)]));
    }
    text
}

fn run(input: &[u8], limits: &CodecLimits, inspect: bool) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let chunk = encode_chunk(input, limits)?;
    let encoded = start.elapsed();
    let start = Instant::now();
    let recovered = decode_chunk(&chunk, limits)?;
    let decoded = start.elapsed();
    if recovered != input {
        return Err("round trip mismatch".into());
    }

    let games = chunk.games.len();
    let moves = chunk.games.iter().map(Vec::len).sum::<usize>();
    let bytes = input.len() as f64;
    let bits_per_move = if moves == 0 {
        0.0
    } else {
        bytes * 8.0 / moves as f64
    };
    let bytes_per_game = if games == 0 {
        0.0
    } else {
        bytes / games as f64
    };
    let move_storage = moves * size_of::<NormalizedMove>();
    let encode_s = encoded.as_secs_f64().max(f64::EPSILON);
    let decode_s = decoded.as_secs_f64().max(f64::EPSILON);
    println!(
        "{} bytes, {games} games, {moves} plies, {bits_per_move:.3} effective bits/ply, {bytes_per_game:.2} bytes/game, equal=true",
        input.len()
    );
    println!("Move elements in memory: {move_storage} bytes");
    println!(
        "Encode {:.3} ms, {:.0} B/s, {:.0} plies/s",
        encode_s * 1000.0,
        bytes / encode_s,
        moves as f64 / encode_s
    );
    println!(
        "Decode {:.3} ms, {:.0} B/s, {:.0} plies/s",
        decode_s * 1000.0,
        bytes / decode_s,
        moves as f64 / decode_s
    );
    if inspect && input.len() <= 64 {
        println!("Canonical coordinate notation");
        for (index, game) in chunk.games.iter().enumerate() {
            println!(
                "Game {}  {}",
                index + 1,
                game.iter()
                    .copied()
                    .map(coordinate)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }
    Ok(())
}

fn benchmark(limits: &CodecLimits) -> Result<(), Box<dyn Error>> {
    for size in [100, 1024, 10 * 1024, 100 * 1024, 1024 * 1024] {
        for dataset in ["zeros", "xorshift32"] {
            let mut state: u32 = 0x4b46_3143;
            let input: Vec<_> = (0..size)
                .map(|_| {
                    if dataset == "zeros" {
                        return 0;
                    }
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state as u8
                })
                .collect();
            println!("{dataset}");
            run(&input, limits, false)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let limits = CodecLimits::default();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => run(b"Hello KnightfallDB!", &limits, true),
        [mode] if mode == "--benchmark" => benchmark(&limits),
        [mode, value] if mode == "--text" => {
            let text = value.to_str().ok_or("text argument must be UTF-8")?;
            run(text.as_bytes(), &limits, true)
        }
        [mode, path] if mode == "--file" => {
            let mut input = Vec::new();
            File::open(path)?
                .take(
                    u64::try_from(limits.max_input_bytes)?
                        .checked_add(1)
                        .ok_or("read limit overflow")?,
                )
                .read_to_end(&mut input)?;
            run(&input, &limits, true)
        }
        _ => Err("usage: round_trip [--text TEXT | --file PATH | --benchmark]".into()),
    }
}
