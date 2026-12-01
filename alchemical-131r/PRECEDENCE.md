# ALCHEMICAL-131R — scoped failure precedence
Authority HOLD. No historical mutation.

130R streaming order: authenticate anchor; check minimum; read next segment;
check cumulative input limit then record limit; validate completed canonical record;
validate ancestry and lifecycle; check inventory on new issuance; on EOF reject
partial record, then rollback, then divergent prefix.

129R snapshot order: input capacity and canonical byte language before anchor
authentication, then ancestry. Consequently multi-fault classifications can differ.
A reader failure is not EOF. Capacity checks apply to the segment offered by BufRead,
so precedence between input and record limits can depend on segmentation.
Do not claim global chunk-independent rejection parity yet.

131R fixtures exercise a contiguous oversized segment, injected reader errors,
record bounds, exact inventory capacity and first excess issuance.
The snapshot reference has no corresponding explicit inventory ceiling.

Next: choose shared admission policy and deterministic first-fault byte-offset
precedence, then qualify against identical multi-fault input across chunk sizes.
All fixtures synthetic. .dlw
