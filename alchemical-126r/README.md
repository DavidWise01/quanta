# ALCHEMICAL-126R — canonical signed fixture exchange
Synthetic fixed Ed25519 seed only; never a production trust key.
From repository root:
node alchemical-126r/fixtures.mjs /tmp/neon126.json
NEON_FIXTURES=/tmp/neon126.json cargo test --manifest-path alchemical-125r/Cargo.toml --test exchange_126r
Nine shared cases compare classifications and every successful result field.
Failure detail strings are not normalized or compared. Duplicate JSON keys, BOM, numeric spelling and strict signature edge cases remain separate differential targets. Authority HOLD. .dlw
