# Code Signing Policy

## Status

- **Windows releases:** Pending approval by [SignPath Foundation](https://signpath.org/).
- **Attribution:** Once approved, official Windows releases are signed with free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Scope

This policy governs official Windows builds of **Yori** (`yori-project/yori`) distributed through [GitHub Releases](https://github.com/yori-project/yori/releases).

- **Signed artifacts:** Official Windows release binaries (`Yori.exe`) and Windows installers produced from tagged releases (`v*`) on `main`.
- **Exclusions:** Pull-request builds, branch builds, local builds, and third-party binaries are never signed with release keys.

## Build and Signing Process

- **GitHub-hosted CI only:** Release artifacts are built exclusively on GitHub-hosted runners (`windows-latest`) in [`.github/workflows/release.yml`](../.github/workflows/release.yml) from committed, version-tagged source on `main`.
- **Origin verification:** Artifacts are uploaded to GitHub Actions workflow storage and submitted to SignPath by artifact ID so SignPath verifies repository, commit, workflow, and runner origin directly through GitHub.
- **Manual approval:** Every signing request requires explicit maintainer approval in the protected `release` environment before any signed artifact is uploaded to a GitHub release draft.
- **Independent checksum signing:** Every release's asset list (`SHA256SUMS`) is additionally signed with Yori's minisign release key (`SHA256SUMS.minisig`) and verified against the pinned public key before publishing.
- **Key custody:** Private code-signing keys remain inside SignPath's HSM; maintainers have no direct access to raw signing key material.

## Team Roles

- **Maintainers & Committers:** `@Matthammond96` — authors and reviews changes, cuts release tags.
- **Signing Approvers:** `@Matthammond96` — reviews and approves release signing requests in GitHub Actions and SignPath.

All maintainers and approvers enforce multi-factor authentication (MFA) on GitHub and SignPath.

## Privacy Policy

Yori does **not** collect telemetry, analytics, crash reports, or personal data. The Windows app connects only to the remote Yori servers you explicitly pair (directly over QUIC or through the encrypted relay you choose) and optionally checks GitHub Releases for updates when enabled.

## Verifying Downloads

Once SignPath signing is active, you can verify the Windows binary or installer in PowerShell:

```powershell
Get-AuthenticodeSignature .\Yori.exe | Format-List Status, SignerCertificate
```

`Status` must be `Valid` with `SignPath Foundation` as the signer. All releases also publish `SHA256SUMS` and `SHA256SUMS.minisig` for cryptographic verification.

## Security & Incident Reporting

To report a security vulnerability, compromised build, or suspicious signature, use GitHub's private vulnerability reporting as described in [SECURITY.md](https://github.com/yori-project/.github/blob/main/SECURITY.md). Never report security incidents in public issues.
