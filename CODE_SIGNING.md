# Code signing policy

Status: Fuku is preparing its application to the SignPath Foundation. Until it is accepted, releases are **not signed**, and each release says so.

Once accepted: free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Team

- Committers and reviewers: [PhucHuwu](https://github.com/PhucHuwu)
- Approvers: [PhucHuwu](https://github.com/PhucHuwu)

Everybody in the team has to use multi-factor authentication for GitHub and SignPath. Changes by others are reviewed before they are merged. An approver confirms every signature by hand.

## What is signed

Only `Fuku.exe` and its installer, for Windows. The app for macOS is not signed by Apple; see [Releasing](docs/releasing.md#macos). All of them are built by the [release workflow](.github/workflows/release.yml) on machines of GitHub, from the source in this repository and without caches. [OpenCode](https://github.com/anomalyco/opencode) and [Tectonic](https://github.com/tectonic-typesetting/tectonic) come with the app as their authors publish them. Their checksums are pinned in [engines](engines), and Fuku does not sign them.

Every release also has checksums and a proof of its origin:

```bash
gh attestation verify Fuku_0.1.11_x64-setup.exe --repo PhucHuwu/Fuku
```

## Privacy

See [PRIVACY.md](PRIVACY.md).

## Reporting a problem

If a signed file does something it should not, open an [issue](https://github.com/PhucHuwu/Fuku/issues). The release is withdrawn and SignPath is asked to revoke the signature.
