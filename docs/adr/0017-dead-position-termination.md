# ADR 17 · Dead-position termination

Status: Proposed for Phase 1B

## Rule and library behavior

[FIDE article 5.2.2](https://handbook.fide.com/chapter/E012023) defines a dead position by the impossibility of checkmate for either side through any legal series. The question is cooperative reachability, not optimal play. Bare kings are dead and can still move. Other dead positions may involve blocked pieces or pawns. Material-only checks cover specific provable patterns and cannot identify every dead position.

[cozy-chess 0.3.4](https://docs.rs/cozy-chess/0.3.4/cozy_chess/struct.Board.html#method.status) generates legal moves and distinguishes zero-move checkmate and stalemate based on check. Its status uses a 100-halfmove threshold and the underlying clock saturates at 100. The library does not provide complete dead position or repetition adjudication. Article 9 distinguishes a 50-move claim from the automatic 75-move draw and gives checkmate precedence. Phase 1B must track its own unsaturated halfmove clock, exact position identities and history to implement those rules.

## Decision proposal

Keep Phase 1A position-level. Phase 1B should classify proven terminal states in a separate game policy. Explore conservative sound recognizers, independently validated endgame analyses based on cooperative reachability, and exact reachability search for bounded position classes. Ordinary win/draw/loss tablebase values assume optimal play and cannot by themselves answer the FIDE deadness question. If exact FIDE deadness for the full admitted state space cannot be implemented and independently validated under explicit work bounds, assign the experimental termination policy a distinct identifier and define exactly which states it stops on. Treat an unresolved search as unknown. Any policy that can continue after a FIDE dead position is ineligible for a strictly FIDE-compliant PGN compatibility claim.

Review whether full FIDE termination is a release gate for every archive or a distinct profile. Require agreed fixtures for bare kings, minor-piece classes, locked structures, positions with a possible mate despite low material, checkmate precedence, fivefold repetition, and the 150-ply threshold. Freeze neither game boundaries nor archive compatibility until the selected profile has independent validation.
