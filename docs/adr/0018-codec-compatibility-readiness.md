# ADR 18 · Codec 1/1 compatibility readiness

Status — Accepted for Phase 1E. Retain draft status.

## Decision

Keep the Phase 1D frame layout, codec ID 1/revision 1, and experimental termination profile byte-for-byte compatible with the checked-in corpus. Optimize the implementation without changing the canonical square and promotion fields, rank order, most-significant-first bit mapping, padding, game ordering and endings, fixed 256-ply boundary, or little-endian move words. Treat any deliberate change that alters persisted bytes or accepted canonical histories as a revision proposal. Review error classification for externally invalid inputs before altering it.

The Phase 1D fixtures remain frozen alongside additional Phase 1E fixtures for special moves. Rust tests consume the committed bytes and the independent python-chess implementation recomputes them. Regeneration is an explicit review operation. The reduced-copy binary paths still validate exact game starts and endings, rank admissibility, zero padding and the declared recovered length.

## Evidence and remaining risks

The [lifecycle contract](../specifications/game-lifecycle.md) validates exact repetition identity, legal en passant, castling rights, the independent halfmove clock, and termination precedence. [ADR 17](0017-dead-position-termination.md) proves the deadness recognizer only for bare kings and one bishop or knight against a bare king. Other cases can require cooperative reachability, including pawn-lock positions. Tablebase draws alone are insufficient. Keep the current experimental result when deadness cannot be established and require a distinct profile for a future rule expansion. Complete FIDE adjudication and PGN interoperability remain separate evidence requirements.

The frame has no self-describing metadata or authenticated integrity. A valid mutation can recover a different payload. Format stabilization should follow archive metadata design, cross-version readback, and stronger fuzz and performance evidence. A short fuzz campaign and a passing fixture corpus support continued engineering, while a production stability statement requires broader evidence.

After Phase 1E review and merge, Phase 2 may design the archive around this explicitly versioned draft and retain regression fixtures. Stable archive guarantees depend on end-to-end recovery and integrity tests with chosen archive metadata and failure handling. [Wire contract](../specifications/game-framing.md) · [Codec verification](../../fuzz/README.md)
