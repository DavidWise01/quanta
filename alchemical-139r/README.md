# ALCHEMICAL-139R — persistent restart qualification
Run: cargo test --manifest-path alchemical-138r/Cargo.toml --test restart_139r

The negative security control deliberately constructs a public Entry without any
witness signatures. The retained 138R append interface accepts a hash-consistent
CONSUME following a matching ISSUE. This is an authentication gap, not a security
pass. Structural restart reconstruction cannot prove historical authorization.

Tests cover reopening the file, consumed identity retention, stale heads,
competing lock ownership, corrupted digest, torn tail and lock quarantine.
Reopening within one process is not a process-kill or power-loss test.
No production records are used. Authority HOLD. .dlw

Next: authenticated append envelope with independently replayable signatures,
trusted issuance policy and a pinned external highwater. Preserve 138R unchanged.
