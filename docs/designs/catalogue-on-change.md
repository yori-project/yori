# T10f.14 · signed catalogue updates on change

[Owner decision](../gates/M10f-catalogue.md)

The registry signs the same payload and catalogue digest. The required
`expires` field is explicitly null for a decision valid until replaced.
Reject an omitted field. For a number, retain the original positive
interval of at most seven days and its exact cutoff. Future issuance
still fails. Keep the independent age check on portable build evidence.

Stage a successor only for a changed catalogue digest, approval set or
block set, or to move a timed policy to the new rule. Check this before
reserving a successor. Keep the existing single writer, protected
checkpoint, offline verification and manual publication. No timer.

A fresh app needs a signed list from the configured service. On review
or refresh, verify and persist the highest generation under the existing
lock. Retain known blocks even across restarts. Never fall back after
invalid input, an interrupted update, a fork or rollback. The same
generation is accepted only for the same payload. Recheck at launch.
A verified offline copy may miss a later block indefinitely, including
when a service keeps serving an old valid generation. The app cannot
prove freshness on a new profile from a signature alone.

Roll out the reader first. Old readers refuse null, so replace the
private preview before publishing. Migrate by reusing the authenticated
catalogue bytes with no changes to the decisions. Compare the generation,
issue time, null expiry, approvals, blocks and both file hashes before
and after deployment. Retain the signed pair if interrupted. Retry only
that pair. A broken local journal still needs verified recovery.
Downgrade to an older preview is unsupported.

Before signing, reserve the successor of the protected checkpoint for
the exact run, commit and operation in protected configuration. Keep
the reservation through any interruption. Preserve the signed public
envelope in the job summary before artifact upload. Archive the verified
pair outside hosted storage before serving it. If a signed successor
might exist and is unrecoverable, stop issuance under that authority.
Never replace it or reuse the generation. Authority replacement requires
separate review and must preserve all blocks.

Prove legacy expiry, refusal of malformed records, offline reopening well
past a week, later withdrawal and block, and refusal to forget a block.
Test the migration and unchanged publication refusal with disposable keys.
