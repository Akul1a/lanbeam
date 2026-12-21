# Copyright 2026 Akul1a
# Distributed under the terms of the MIT License.

EAPI=8

DESCRIPTION="Zero-config encrypted LAN file & clipboard beam"
HOMEPAGE="https://github.com/Akul1a/lanbeam"
SRC_URI="https://github.com/Akul1a/lanbeam/archive/refs/tags/v${PV}.tar.gz -> ${P}.tar.gz"

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64 ~arm64"

RDEPEND=""
DEPEND="${RDEPEND}"

# Rust packages in Gentoo pull in a vendored crate environment.
BDEPEND="virtual/rust"

src_unpack() {
	default
	# Tarball unpacks to lanbeam-${PV}.
}

src_compile() {
	cargo build --release --locked || die "cargo build failed"
}

src_install() {
	dobin target/release/lanbeam
	dodoc README.md CHANGELOG.md CONTRIBUTING.md
}
