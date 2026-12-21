# lanbeam

[![Release](https://img.shields.io/github/v/release/Akul1a/lanbeam?sort=semver)](https://github.com/Akul1a/lanbeam/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/Akul1a/lanbeam/release.yml?branch=main&label=build)](https://github.com/Akul1a/lanbeam/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.74%2B-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/platform-linux-lightgrey.svg)](#installation)

**lanbeam** — Zero-Config Encrypted LAN File & Clipboard Beam.
A blazing-fast peer-to-peer tool to move files, folders, and text across your
local network using nothing but a QR code. No internet, no servers, no accounts.

```
   ┌──────────────┐        Wi-Fi / LAN        ┌──────────────┐
   │  your laptop │  ──────  QR + HTTP  ─────▶ │ phone / PC    │
   │ lanbeam send │                           │  scan → grab  │
   └──────────────┘                           └──────────────┘
       one-shot HTTP server with a random token in the URL,
       encoded as a compact Unicode QR code in your terminal.
```

## Features

- 🔒 **Encrypted, tokenised URLs** — a random token guards every download.
- 📱 **Scan and go** — a compact Unicode QR code renders in any terminal.
- ⚡ **Zero configuration** — no accounts, no daemons, no cloud.
- 🛰️ **Works offline** — pure LAN traffic over `std::net`.
- 🦀 **Small static binary** — `lto`, `strip`, `codegen-units=1`, `panic=abort`.

## Usage

```console
$ lanbeam send ./holiday.mp4
lanbeam v0.3.2
payload: holiday.mp4 (134217728 bytes)
url:     http://192.168.1.42:53412/dl/Aq7Fb29Xd0Ke1ZpQ/holiday.mp4
token:   Aq7Fb29Xd0Ke1ZpQ

  Scan to download:
  ▐▛███▜▌ ...

◉ listening on 0.0.0.0:53412 — waiting for a download…
```

Scan the QR with your phone, open the link in any browser, and the file will
download. The server shuts down automatically after a single transfer; pass
`--keep` to keep it alive for more downloads.

Sending a whole folder works the same way — lanbeam streams it into a
`.tar.gz` on the fly:

```console
$ lanbeam send ./photos/
payload: photos.tar.gz (52428800 bytes)
```

### Receiving from a phone

Run `lanbeam receive` to open a dark, drag-and-drop upload page. Drop files
from your phone's browser and they land straight in your chosen directory:

```console
$ lanbeam receive --out ~/Downloads
saving uploads to: /home/you/Downloads
open this in a browser: http://192.168.1.42:40123
✓ received beach.jpg (2481233 bytes)
```

### Beam by PIN (no QR needed)

Every `send` also announces a short 4-digit PIN on the LAN. On another machine
that has lanbeam installed, just type the PIN — discovery, download, and the
SHA-256 check all happen in one step:

```console
$ lanbeam send big.iso --pin 4321          # sender
pin:     4321 (lanbeam get <PIN> from another machine)

$ lanbeam get 4321                          # receiver
◌ searching the LAN for PIN 4321…
✓ found sender at 192.168.1.42 — big.iso (file)
████████████████████████████████ 100% 842.0 MiB/842.0 MiB
✓ saved big.iso — SHA-256 verified
```

### Beam text & clipboard

Send a snippet or pipe anything into stdin — the receiver gets a browser page
with a one-click **Copy** button, or raw text on stdout via `lanbeam get`:

```console
$ echo "https://example.com/token" | lanbeam send --text   # or: lanbeam send --text
payload: clipboard.txt [text] (26 bytes)

$ lanbeam get 4321                                         # on the other machine
── received text ──
https://example.com/token
```

### Options

| Flag | Applies to | Effect |
|---|---|---|
| `--keep` | `send` | keep serving after the first download |
| `--pin <PIN>` | `send` | announce a fixed 4-digit PIN |
| `--text` | `send` | read stdin as text and show a copy page |
| `--port <PORT>` | `send` | bind a fixed TCP port |
| `--timeout <SEC>` | `send` / `get` | give up waiting after N seconds |
| `--out <DIR>` | `receive` | directory for incoming uploads |

## Installation

### Cargo (any distro)

```sh
cargo install --git https://github.com/Akul1a/lanbeam --tag v0.3.2
```

### Prebuilt binaries

Grab a static binary or package from the
[releases page](https://github.com/Akul1a/lanbeam/releases):

| Artifact | Target |
|---|---|
| `lanbeam-*-x86_64-unknown-linux-musl.tar.gz` | static x86_64 |
| `lanbeam-*-aarch64-unknown-linux-musl.tar.gz` | static aarch64 |
| `lanbeam_*_amd64.deb` / `*_arm64.deb` | Debian / Ubuntu |
| `lanbeam-*.x86_64.rpm` / `*.aarch64.rpm` | Fedora / RHEL / openSUSE |

### From source

```sh
git clone https://github.com/Akul1a/lanbeam
cd lanbeam
make build          # or: cargo build --release
sudo make install   # installs to /usr/local/bin
```

### Gentoo

```sh
mkdir -p /etc/portage/local/lanbeam
cp contrib/gentoo/lanbeam-0.3.2.ebuild /etc/portage/local/lanbeam/
cd /etc/portage/local/lanbeam && ebuild lanbeam-0.3.2.ebuild manifest
sudo emerge --ask =lanbeam-0.3.2
```

### Arch / AUR

```sh
cd contrib/aur
makepkg -si
```

### Quick install script

```sh
curl -fsSL https://raw.githubusercontent.com/Akul1a/lanbeam/main/install.sh | sh
```

## How it works

1. `lanbeam send <PATH>` detects your LAN IPv4 address and binds an HTTP
   listener on a random port.
2. It generates a random URL token, builds `http://<ip>:<port>/dl/<token>/<name>`,
   and renders that URL as a QR code.
3. The receiver scans the code, opens the URL, and streams the payload.
4. The server verifies the token, sends the file, and exits after one delivery
   (unless `--keep` is set).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Bug reports and pull requests are welcome.

## License

MIT © 2026 Akul1a — see [LICENSE](LICENSE).
