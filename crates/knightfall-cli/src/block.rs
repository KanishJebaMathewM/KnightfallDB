use std::{
    error::Error,
    ffi::OsStr,
    fs::File,
    io::{Read, Write},
    path::Path,
};

use knightfall_codec::{
    CodecContext, CodecLimits, NormalizedMove, decode_binary, encode_binary, parse_frame,
};

pub(crate) fn encode(input: &OsStr, output: &OsStr) -> Result<(), Box<dyn Error>> {
    let limits = CodecLimits::default();
    let payload = read_bounded(Path::new(input), limits.max_input_bytes)?;
    let frame = encode_binary(&payload, &limits)?;
    write_new(Path::new(output), &frame)?;
    println!(
        "Encoded {} payload bytes into {} frame bytes. Decode with --expected-bytes {}.",
        payload.len(),
        frame.len(),
        payload.len()
    );
    Ok(())
}

pub(crate) fn decode(input: &OsStr, size: &OsStr, output: &OsStr) -> Result<(), Box<dyn Error>> {
    let limits = CodecLimits::default();
    let context = context(size)?;
    let frame = read_bounded(Path::new(input), limits.max_frame_bytes)?;
    let payload = decode_binary(&frame, &context, &limits)?;
    write_new(Path::new(output), &payload)?;
    println!("Recovered {} bytes.", payload.len());
    Ok(())
}

pub(crate) fn inspect(input: &OsStr, size: &OsStr) -> Result<(), Box<dyn Error>> {
    let limits = CodecLimits::default();
    let context = context(size)?;
    let frame = read_bounded(Path::new(input), limits.max_frame_bytes)?;
    let chunk = parse_frame(&frame, &context, &limits)?;
    let moves: usize = chunk.games.iter().map(Vec::len).sum();
    println!("Payload bytes: {}", chunk.payload_len);
    println!("Frame bytes: {}", frame.len());
    println!("Games: {}", chunk.games.len());
    println!("Plies: {moves}");
    if chunk.payload_len == 0 {
        println!("Storage amplification: undefined for an empty payload");
    } else {
        println!(
            "Storage amplification: {:.3}×",
            frame.len() as f64 / chunk.payload_len as f64
        );
    }
    if chunk.payload_len <= 64 {
        println!("Canonical coordinate notation");
        for (index, game) in chunk.games.iter().enumerate() {
            let moves = game
                .iter()
                .copied()
                .map(coordinate)
                .collect::<Vec<_>>()
                .join(" ");
            println!("Game {}  {moves}", index + 1);
        }
    }
    Ok(())
}

fn context(size: &OsStr) -> Result<CodecContext<'static>, Box<dyn Error>> {
    let len = size
        .to_str()
        .ok_or("expected byte length must be a decimal integer")?;
    Ok(CodecContext::v1(len.parse()?))
}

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

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let read_limit = u64::try_from(limit)?
        .checked_add(1)
        .ok_or("read limit overflow")?;
    let mut bytes = Vec::new();
    File::open(path)?.take(read_limit).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(format!("input exceeds the {limit}-byte limit").into());
    }
    Ok(bytes)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
    File::create_new(path)?.write_all(bytes)?;
    Ok(())
}
