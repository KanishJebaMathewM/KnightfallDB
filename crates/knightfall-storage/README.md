# Immutable storage contract

`knightfall-storage` defines opaque IDs, provider capabilities, staged and published states, typed storage failures, candidate enumeration, and verified object/range reads. `publish_verified` seals a receipt after the chosen provider publishes and verifies its object. The contract exposes identifiers instead of physical paths. Provider adapters are trusted to honor their advertised synchronization level. [Filesystem implementation](../../providers/filesystem/README.md)
