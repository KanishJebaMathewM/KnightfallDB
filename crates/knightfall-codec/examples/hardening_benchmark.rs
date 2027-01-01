use std::{
    env,
    error::Error,
    hint::black_box,
    time::{Duration, Instant},
};

use knightfall_chess::{Game, TerminationProfile};
use knightfall_codec::{
    CodecContext, CodecLimits, decode_binary, decode_chunk, encode_binary, encode_chunk,
    parse_frame, serialize_frame,
};

type Measurement = Result<(), Box<dyn Error>>;

fn elapsed<T>(operation: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    (operation(), start.elapsed().as_secs_f64() * 1000.0)
}

fn sample(kind: &str, size: usize) -> Vec<u8> {
    let pattern: &[u8] = match kind {
        "zeros" => &[0],
        "pattern" => b"\0\xff\xff\x10\x80",
        "text" => b"KnightfallDB stores bytes as legal chess moves.\n",
        "json" => b"{\"record\":123,\"enabled\":true,\"name\":\"sample\"}\n",
        "csv" => b"123,knightfall,true,0.35\n",
        _ => {
            let mut state = 0x4b46_3143u32;
            return (0..size)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state as u8
                })
                .collect();
        }
    };
    pattern.iter().copied().cycle().take(size).collect()
}

fn measure(kind: &str, size: usize, repeats: usize) -> Measurement {
    let limits = CodecLimits::default();
    let input = sample(kind, size);
    let context = CodecContext::v1(size);
    let mut timings = [
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut metrics = (0, 0, 0);
    for _ in 0..repeats {
        let (chunk, encode) = elapsed(|| encode_chunk(&input, &limits));
        let chunk = chunk?;
        let (frame, serialize) = elapsed(|| serialize_frame(&chunk, &limits));
        let frame = frame?;
        let (parsed, parse) = elapsed(|| parse_frame(&frame, &context, &limits));
        let (bytes, decode) = elapsed(|| decode_chunk(&chunk, &limits));
        let (direct_frame, direct_encode) = elapsed(|| encode_binary(&input, &limits));
        let direct_frame = direct_frame?;
        let (direct_bytes, direct_decode) =
            elapsed(|| decode_binary(&direct_frame, &context, &limits));
        assert_eq!(parsed?, chunk);
        assert_eq!(bytes?, input);
        assert_eq!(direct_frame, frame);
        assert_eq!(direct_bytes?, input);
        metrics = (
            frame.len(),
            chunk.games.len(),
            chunk.games.iter().map(Vec::len).sum::<usize>(),
        );
        for (values, value) in timings.iter_mut().zip([
            encode,
            serialize,
            parse,
            decode,
            direct_encode,
            direct_decode,
        ]) {
            values.push(value);
        }
    }
    let [
        encode,
        serialize,
        parse,
        decode,
        direct_encode,
        direct_decode,
    ] = timings.map(|mut values| {
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    });
    let (frame, games, plies) = metrics;
    let bits = (size * 8) as f64 / plies as f64;
    let moves = plies as f64 / games as f64;
    let bytes = frame as f64 / games as f64;
    let amplification = frame as f64 / size as f64;
    let total_ms = direct_encode + direct_decode;
    println!(
        "{kind},{size},{frame},{games},{plies},{moves:.3},{bits:.3},{bytes:.3},{amplification:.3},{encode:.3},{serialize:.3},{parse:.3},{decode:.3},{direct_encode:.3},{direct_decode:.3},{total_ms:.3}"
    );
    Ok(())
}

fn probe() -> Measurement {
    let limits = CodecLimits::default();
    for kind in ["zeros", "entropy"] {
        let chunk = encode_chunk(&sample(kind, 64 * 1024), &limits)?;
        let mut generate = Duration::ZERO;
        let mut apply = Duration::ZERO;
        let start = Instant::now();
        let mut plies = 0;
        for moves in &chunk.games {
            let mut game = Game::new(TerminationProfile::ExperimentalV1, 256)?;
            for &mv in moves {
                let begin = Instant::now();
                black_box(game.position().legal_moves()?);
                generate += begin.elapsed();
                let begin = Instant::now();
                black_box(game.play(mv)?);
                apply += begin.elapsed();
                plies += 1;
            }
        }
        println!(
            "{kind}: {plies} plies, canonical generation {:?}, validated apply/adjudicate {:?}, total {:?}",
            generate,
            apply,
            start.elapsed()
        );
    }
    Ok(())
}

fn parallel() -> Measurement {
    let limits = CodecLimits::default();
    let chunks: Vec<_> = (0..8)
        .map(|index| {
            let mut bytes = sample("entropy", 64 * 1024);
            bytes[0] = index;
            bytes
        })
        .collect();
    let expected: Vec<_> = chunks
        .iter()
        .map(|data| encode_binary(data, &limits))
        .collect::<Result<_, _>>()?;
    let available = std::thread::available_parallelism()?.get();
    let mut baseline = 0.0;
    for workers in [1, 2, 4, 8]
        .into_iter()
        .filter(|workers| *workers <= available)
    {
        let mut times = Vec::new();
        for _ in 0..3 {
            let (results, ms) = elapsed(|| {
                std::thread::scope(|scope| {
                    let jobs: Vec<_> = chunks
                        .chunks(chunks.len().div_ceil(workers))
                        .map(|batch| {
                            scope.spawn(|| {
                                batch
                                    .iter()
                                    .map(|input| {
                                        let frame = encode_binary(input, &limits).unwrap();
                                        let restored = decode_binary(
                                            &frame,
                                            &CodecContext::v1(input.len()),
                                            &limits,
                                        )
                                        .unwrap();
                                        assert_eq!(&restored, input);
                                        frame
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                        .collect();
                    jobs.into_iter()
                        .flat_map(|job| job.join().unwrap())
                        .collect::<Vec<_>>()
                })
            });
            assert_eq!(results, expected);
            times.push(ms);
        }
        times.sort_by(f64::total_cmp);
        let median = times[1];
        if workers == 1 {
            baseline = median;
        }
        println!(
            "{workers} workers, {median:.3} ms, {:.0} B/s, speedup {:.3}, efficiency {:.1}%",
            (chunks.len() * chunks[0].len()) as f64 * 1000.0 / median,
            baseline / median,
            100.0 * baseline / median / workers as f64
        );
    }
    Ok(())
}

fn main() -> Measurement {
    let mode = env::args().nth(1).unwrap_or_else(|| "full".into());
    if mode == "probe" {
        return probe();
    }
    if mode == "parallel" {
        return parallel();
    }
    let (large, repeats) = match mode.as_str() {
        "quick" => (vec![64 * 1024], 3),
        "full" => (vec![64 * 1024, 256 * 1024, 1024 * 1024], 3),
        _ => return Err("expected quick, full, or probe".into()),
    };
    println!(
        "dataset,input_bytes,frame_bytes,games,plies,plies_per_game,bits_per_ply,frame_bytes_per_game,amplification,encode_ms,serialize_ms,parse_ms,decode_ms,direct_encode_ms,direct_decode_ms,total_of_direct_medians_ms"
    );
    for size in [100, 1024, 10 * 1024] {
        for kind in ["zeros", "pattern", "text", "json", "csv", "entropy"] {
            measure(kind, size, repeats)?;
        }
    }
    for size in large {
        for kind in ["zeros", "entropy"] {
            measure(kind, size, repeats)?;
        }
    }
    Ok(())
}
