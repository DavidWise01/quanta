# ALCHEMICAL-112R
Canonical UTF-8 ASCII pipe-separated trace; LF after every record; no header. Fields: seed, path, step, event, result, last, high, good, open, active, cancel, quarantine, authority. Absent timestamps use "-"; booleans 0/1; decimal integers. TICK represents snapshot-only tick calls. Negative reverse timestamp is mapped to u64::MAX on Rust input, outside the admitted domain.
3 seeds x 8^3 histories x 3 transitions = 4608 expected rows per substrate.
Run from repository root:
node alchemical-112r/trace.mjs js.trace
rustc --edition=2021 alchemical-112r/trace.rs -o trace-runner
./trace-runner > rust.trace
cmp js.trace rust.trace
sha256sum js.trace rust.trace
Requires Rust 1.82+ for retained machine API. No execution or digest claimed by source readback. Authority HOLD. .dlw
