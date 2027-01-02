# Local immutable filesystem provider

`knightfall-filesystem` implements the provider contract with exclusive staging and storage root locking, bounded verified reads, and no-clobber hard-link publication. Configure a private local root with same-filesystem paths and hard-link support. The mode selected at initialization remains bound to the catalog on open. [Root layout, supported modes and operator responsibilities](../../docs/specifications/storage.md)
