# ALCHEMICAL-221R — exhaustive primary-record mutation
Original 219R artifact 15722303127, run 47109981872.
ZIP SHA-256: ab6c40e2bb6697a2dc7abf3d59467d3b3913fba360dace3f2bd047d225ba1e9b
Manifest SHA-256: bbedb610bf0bb39ad8ddc20bc575d6f6ea1182f9589b2fb24b9f890476709078

220R run 47116406411 passed seven paired decisions, fourteen invocations.
221R targets 97 primary records × 3 mutations × 2 runtimes = 582 rejection decisions, plus four original-corpus control acceptances.
Deletion and truncation retain the original manifest pin. Substitution recalculates the test manifest and digest to exercise deeper receipt seals or signatures. Each case restores exact original record and manifest bytes in a disposable extraction; the original ZIP is never modified. Both verifiers must exit 1 with a HOLD diagnostic, not merely fail to launch. JSON output records each decision. Python runs in a virtual environment to isolate the prior dependency conflict warning.
Scope: primary-record mutations only; not all corpus files, not arbitrary byte exhaustiveness. Native execution and independent custody remain unverified. Authority HOLD. .dlw
