use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use knightfall_chess::Position;
use knightfall_codec::{CodecLimits, EncodedChunk, NormalizedMove, decode_chunk, encode_chunk};

fn bytes(hex: &str) -> Vec<u8> {
    assert_eq!(hex.len() % 2, 0);
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn parse_move(uci: &str) -> NormalizedMove {
    let uci = uci.as_bytes();
    let square = |file: u8, rank: u8| (rank - b'1') * 8 + (file - b'a');
    let promotion = uci.get(4).map_or(0, |code| {
        b" nbrq"
            .iter()
            .position(|candidate| candidate == code)
            .unwrap() as u8
    });
    NormalizedMove::try_new(square(uci[0], uci[1]), square(uci[2], uci[3]), promotion).unwrap()
}

fn move_text(mv: NormalizedMove) -> String {
    let (from, to, promotion) = mv.components();
    let mut result = String::new();
    for square in [from, to] {
        result.push(char::from(b'a' + square % 8));
        result.push(char::from(b'1' + square / 8));
    }
    if promotion != 0 {
        result.push(char::from(b" nbrq"[usize::from(promotion)]));
    }
    result
}

fn compare(line: &str, limits: &CodecLimits) -> String {
    let fields: Vec<_> = line.split('|').collect();
    assert_eq!(fields.len(), 9);
    let payload = bytes(fields[0]);
    let expected = bytes(fields[7]);
    let games = if fields[8].is_empty() {
        Vec::new()
    } else {
        fields[8]
            .split('/')
            .map(|game| game.split_whitespace().map(parse_move).collect())
            .collect()
    };
    let reference = EncodedChunk {
        codec_id: fields[1].parse().unwrap(),
        revision: fields[2].parse().unwrap(),
        termination_profile: fields[3].into(),
        payload_len: payload.len(),
        games,
    };
    let rust = encode_chunk(&payload, limits).unwrap();
    assert_eq!(rust, reference, "payload {}", fields[0]);
    assert_eq!(decode_chunk(&reference, limits).unwrap(), expected);
    assert_eq!(expected, payload);
    let mut capacity = 0;
    let mut forced = 0;
    for moves in &rust.games {
        let mut board = Position::initial();
        for &mv in moves {
            let count = board.legal_moves().unwrap().len();
            capacity += count.ilog2() as usize;
            forced += usize::from(count == 1);
            board.play(mv).unwrap();
        }
    }
    assert_eq!(payload.len() * 8, fields[4].parse::<usize>().unwrap());
    assert_eq!(
        capacity - payload.len() * 8,
        fields[5].parse::<usize>().unwrap()
    );
    assert_eq!(forced, fields[6].parse::<usize>().unwrap());
    let serialized_games = rust
        .games
        .iter()
        .map(|moves| {
            moves
                .iter()
                .copied()
                .map(move_text)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("/");
    format!("{}|{serialized_games}\n", fields[0])
}

#[test]
fn draft_golden_chunks() {
    let limits = CodecLimits::default();
    for line in include_str!("../fixtures/draft-codec-v1.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        compare(line, &limits);
    }
}

#[test]
#[ignore = "requires the pinned external python-chess reference"]
fn python_chess_codec_differential() {
    let python = std::env::var_os("KNIGHTFALL_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference_codec.py");
    let emitted = Command::new(&python)
        .arg(&script)
        .arg("emit")
        .output()
        .unwrap();
    assert!(
        emitted.status.success(),
        "{}",
        String::from_utf8_lossy(&emitted.stderr)
    );
    let limits = CodecLimits::default();
    let mut verified = Command::new(&python)
        .arg(script)
        .arg("verify")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut stdin = verified.stdin.take().unwrap();
    let mut cases = 0;
    let mut plies = 0;
    let mut forced = 0;
    let mut games = 0;
    for line in std::str::from_utf8(&emitted.stdout).unwrap().lines() {
        let record = compare(line, &limits);
        stdin.write_all(record.as_bytes()).unwrap();
        cases += 1;
        let (metadata, history) = line.rsplit_once('|').unwrap();
        forced += metadata
            .split('|')
            .nth(6)
            .unwrap()
            .parse::<usize>()
            .unwrap();
        if !history.is_empty() {
            games += history.split('/').count();
            plies += history.split('/').flat_map(str::split_whitespace).count();
        }
    }
    drop(stdin);
    let verified = verified.wait_with_output().unwrap();
    assert!(verified.status.success());
    assert_eq!(
        String::from_utf8(verified.stdout)
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap(),
        cases
    );
    assert_eq!(cases, 331);
    println!(
        "Verified {cases} payloads in both directions across {games} games and {plies} plies ({forced} forced)"
    );
}

fn compare_frame(line: &str, limits: &CodecLimits) -> String {
    use knightfall_codec::{
        CodecContext, decode_binary, encode_binary, parse_frame, serialize_frame,
    };

    let (record, frame_hex) = line.rsplit_once('|').unwrap();
    compare(record, limits);
    let payload_hex = record.split_once('|').unwrap().0;
    let payload = bytes(payload_hex);
    let reference = bytes(frame_hex);
    let context = CodecContext::v1(payload.len());
    let chunk = encode_chunk(&payload, limits).unwrap();
    let frame = serialize_frame(&chunk, limits).unwrap();
    assert_eq!(frame, reference);
    assert_eq!(encode_binary(&payload, limits).unwrap(), frame);
    assert_eq!(parse_frame(&reference, &context, limits).unwrap(), chunk);
    assert_eq!(
        decode_binary(&reference, &context, limits).unwrap(),
        payload
    );
    let actual_hex: String = frame.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{payload_hex}|{actual_hex}\n")
}

#[test]
fn draft_golden_binary_frames() {
    let limits = CodecLimits::default();
    for line in include_str!("../fixtures/draft-frames-v1.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        compare_frame(line, &limits);
    }
}

#[test]
fn hardening_special_move_frames() {
    let limits = CodecLimits::default();
    for line in include_str!("../fixtures/hardening-frames-v1.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
    {
        let (event, frame) = line.split_once('|').unwrap();
        assert!(["promotion", "en-passant", "castling"].contains(&event));
        compare_frame(frame, &limits);
    }
}

#[test]
#[ignore = "requires the pinned external python-chess reference"]
fn python_chess_frame_differential() {
    use knightfall_codec::{CodecContext, decode_binary, parse_frame};

    let python = std::env::var_os("KNIGHTFALL_TEST_PYTHON").unwrap_or_else(|| "python".into());
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/reference_frame.py");
    let emit = Command::new(&python)
        .arg(&script)
        .arg("emit")
        .output()
        .unwrap();
    assert!(
        emit.status.success(),
        "{}",
        String::from_utf8_lossy(&emit.stderr)
    );

    let limits = CodecLimits::default();
    let mut verify = Command::new(&python)
        .arg(&script)
        .arg("verify")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let mut stdin = verify.stdin.take().unwrap();
    let extended = Command::new(&python)
        .arg(&script)
        .arg("emit-extended")
        .output()
        .unwrap();
    assert!(
        extended.status.success(),
        "{}",
        String::from_utf8_lossy(&extended.stderr)
    );
    let extra: usize =
        std::env::var("KNIGHTFALL_REFERENCE_CASES").map_or(2048, |text| text.parse().unwrap());
    let mut cases = 0;
    let mut frame_bytes = 0;
    for line in std::str::from_utf8(&emit.stdout)
        .unwrap()
        .lines()
        .chain(std::str::from_utf8(&extended.stdout).unwrap().lines())
    {
        let rust = compare_frame(line, &limits);
        stdin.write_all(rust.as_bytes()).unwrap();
        frame_bytes += rust.trim_end().split_once('|').unwrap().1.len() / 2;
        cases += 1;
    }
    drop(stdin);
    let result = verify.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8(result.stdout)
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap(),
        cases
    );
    assert_eq!(cases, 331 + extra + 2);

    let hardening = Command::new(&python)
        .arg(&script)
        .arg("hardening")
        .output()
        .unwrap();
    assert!(
        hardening.status.success(),
        "{}",
        String::from_utf8_lossy(&hardening.stderr)
    );
    assert_eq!(
        std::str::from_utf8(&hardening.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        include_str!("../fixtures/hardening-frames-v1.txt")
            .lines()
            .filter(|line| !line.starts_with('#'))
            .collect::<Vec<_>>()
    );

    let rejected = Command::new(&python)
        .arg(script)
        .arg("malformed")
        .output()
        .unwrap();
    assert!(
        rejected.status.success(),
        "{}",
        String::from_utf8_lossy(&rejected.stderr)
    );
    let actual = std::str::from_utf8(&rejected.stdout)
        .unwrap()
        .lines()
        .collect::<Vec<_>>();
    let expected = include_str!("../fixtures/malformed-frames-v1.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    for line in &actual {
        let fields: Vec<_> = line.split('|').collect();
        let context = CodecContext::v1(fields[1].parse().unwrap());
        let frame = bytes(fields[2]);
        assert!(
            parse_frame(&frame, &context, &limits).is_err(),
            "{}",
            fields[0]
        );
        assert!(
            decode_binary(&frame, &context, &limits).is_err(),
            "{}",
            fields[0]
        );
    }
    println!(
        "Verified {cases} canonical frames ({frame_bytes} bytes) in both directions and {} shared malformed frames",
        actual.len()
    );
}
