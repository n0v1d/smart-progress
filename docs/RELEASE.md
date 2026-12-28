# Momentum — Releases and installing

## Make a release

1. Set `version` in the root `Cargo.toml` (under `[workspace.package]`), run `cargo check`, and commit
   it with `Cargo.lock`.
2. Tag that commit with the same number and push the tag:

```bash
git tag v0.1.0
```

```bash
git push origin v0.1.0
```

GitHub runs every check, builds the three installers and makes a **draft** release with them and
`SHA256SUMS`. Nobody else can see a draft. Read it on GitHub and press **Publish** when you are happy.
The release step has not run yet: it first runs with your first tag.

## Install

| Computer | File |
| --- | --- |
| Mac with Apple silicon (M1 or newer) | `Momentum_<version>_aarch64.dmg` |
| Mac with Intel | `Momentum_<version>_x64.dmg` |
| Windows 10 or 11 | `Momentum_<version>_x64-setup.exe` |

To check a download, compare its checksum with `SHA256SUMS`: `shasum -a 256 <file>` on macOS,
`Get-FileHash <file>` in PowerShell.

The installers are not signed, so the first start needs one extra step:

- **macOS:** open the app once, then System Settings → Privacy & Security → **Open Anyway**. If macOS
  says the app is damaged, run `xattr -dr com.apple.quarantine /Applications/Momentum.app`.
- **Windows:** in the SmartScreen box choose **More info** → **Run anyway**.

After an update, macOS asks for your Keychain password again because the unsigned app looks new to it.
Choose **Always Allow**.

## Updates

Updates are manual: there is no automatic updater yet. An automatic one needs its own signing key, which
must be kept safe for as long as the app is used, and a public place to download from.

1. Back up the server, then update it ([DEPLOYMENT.md](DEPLOYMENT.md), section 7).
2. Install the new app over the old one. Your settings, sign-in and offline changes stay.

Update the server first. An app that is too old for the server says so.

## Signing and notarisation

Not set up, because both cost money.

| Platform | What it needs |
| --- | --- |
| macOS | Apple Developer Program (yearly fee), a "Developer ID Application" certificate, and notarisation. Tauri reads `APPLE_CERTIFICATE`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` and `APPLE_TEAM_ID` from GitHub secrets. Remove `signingIdentity: "-"` from `tauri.conf.json`. |
| Windows | A code-signing certificate or Microsoft's Trusted Signing service, configured under `bundle.windows`. |

## Check before trusting a release

GitHub builds and tests on Windows, but nobody has used the app on a real Windows computer yet. On each
computer:

- [ ] Install, start, connect to the server and sign in.
- [ ] Close and reopen: still signed in.
- [ ] Log progress, tick a task, run a short focus timer, write a journal entry with a file.
- [ ] Turn the network off, log progress, turn it on: it arrives.
- [ ] A reminder appears as a system notification.
- [ ] Tray or menu bar icon, closing to it, and opening at startup.
- [ ] `Ctrl`/`⌘` + `K`, and the global search shortcut.
- [ ] Account → Export everything: the zip opens and holds your data.
- [ ] Install a newer version over it: nothing is lost.
