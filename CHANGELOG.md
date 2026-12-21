# Changelog

All notable changes to this project are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.2] - 2026-12-21

### Added

- `lanbeam send --text` and stdin piping (`echo ... | lanbeam send`): text is
  served through a dark browser page with a one-click **Copy** button.
- `lanbeam get` prints received text straight to stdout (switches to raw mode
  for text payloads and verifies SHA-256).
- `--timeout <SEC>` on `send` (stop waiting for a download) and `get`
  (stop discovery/download).
- `--port <PORT>` to bind the sender to a fixed TCP port.

### Changed

- `send` now accepts an optional path; with no path it reads stdin.

## [0.3.0] - 2026-12-21

### Added

- `lanbeam get <CODE>` — UDP LAN discovery by a short 4-digit PIN.
- `lanbeam send --pin <PIN>` — announce a fixed PIN instead of a random one.
- Send now broadcasts the PIN, HTTP port, file name, token, and SHA-256 over
  the multicast group so other machines can find it automatically.
- Downloads show a live progress bar and are verified against the sender's
  SHA-256 before being kept.
- `get` never overwrites an existing file: it downloads to `name.1.ext` etc.

## [0.2.0] - 2026-12-21

### Added

- `lanbeam receive` — a dark, drag-and-drop web page to send files from a
  phone or PC to the machine running lanbeam, straight over the LAN.
- Folder support in `lanbeam send <DIR>`: directories are streamed into a
  temporary `.tar.gz` on the fly and served like a single file.
- Upload progress bar and per-file status on the receive page.
- Filename sanitisation on the receive path to prevent path traversal.

## [0.1.0] - 2026-12-21

### Added

- `lanbeam send <PATH>` — serve a single file over a one-shot HTTP server.
- Random URL token embedded in the download path so only the QR holder can fetch.
- Compact Unicode QR code rendered straight in the terminal.
- Local IPv4 auto-detection for building the scannable URL.
- `--keep` flag to keep serving after the first successful download.
- MIT license, contributing guide, issue/PR templates, Makefile, `install.sh`.
- Gentoo ebuild and AUR PKGBUILD packaging.
- GitHub Actions release workflow (musl static builds for x86_64/aarch64, `.deb`, `.rpm`).

[Unreleased]: https://github.com/Akul1a/lanbeam/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/Akul1a/lanbeam/releases/tag/v0.3.2
[0.3.0]: https://github.com/Akul1a/lanbeam/releases/tag/v0.3.0
[0.2.0]: https://github.com/Akul1a/lanbeam/releases/tag/v0.2.0
[0.1.0]: https://github.com/Akul1a/lanbeam/releases/tag/v0.1.0
