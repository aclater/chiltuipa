%global debug_package %{nil}
# The dependencies are the ones rpm finds in the program itself.
#
# Two ways to build this package:
#   COPR and plain rpmbuild: from the source archive of this repository, with the
#   network on (cargo fetches Chilpa at the commit Cargo.lock pins). .copr/Makefile
#   makes the source rpm and sets pkg_version, pkg_release and commit below.
#   packaging/build.sh: "rpmbuild --with prebuilt", the program built beforehand.
%bcond_with prebuilt
%{!?pkg_version:%global pkg_version 0.1.0}
%{!?pkg_release:%global pkg_release 2}
%{!?commit:%global commit unknown}
%global crate_licenses_default Apache-2.0 AND BSD-3-Clause AND CDLA-Permissive-2.0 AND ISC AND MIT AND MPL-2.0 AND Unicode-3.0 AND Unlicense AND Zlib
Name:           chiltuipa
Version:        %{pkg_version}
Release:        %{pkg_release}%{?dist}
Summary:        Terminal interface for the Chilpa music player
License:        %{?crate_licenses}%{!?crate_licenses:%{crate_licenses_default}}
URL:            https://github.com/chiltuipa/chiltuipa
Obsoletes:      chilpa-tui < 0.1.1
Provides:       chilpa-tui = %{version}-%{release}
%if %{with prebuilt}
Source0:        chiltuipa
Source1:        LICENSE
Source2:        LICENSE.chilpa
Source3:        THIRD-PARTY-LICENSES.txt
Source4:        README.md
Source5:        io.github.chiltuipa.Chiltuipa.desktop
Source6:        io.github.chiltuipa.Chiltuipa.svg
Source7:        icon-16.png
Source8:        icon-32.png
Source9:        icon-48.png
Source10:       icon-64.png
Source11:       icon-128.png
Source12:       icon-256.png
%else
Source0:        %{name}-%{commit}.tar.gz
BuildRequires:  rust cargo gcc gcc-c++ clang clang-devel cmake nasm pkgconf-pkg-config
BuildRequires:  alsa-lib-devel jack-audio-connection-kit-devel pulseaudio-libs-devel pipewire-devel
BuildRequires:  dbus-devel openssl-devel sqlite-devel make perl-core git-core jq binutils
BuildRequires:  desktop-file-utils
%endif

%description
Chilpa in a terminal: library, search, queue and playback.
An independent project, not part of Chilpa. It has its own program name, chiltuipa, and shares no file
with the Chilpa packages.

%prep
%if %{without prebuilt}
%autosetup -n %{name}-%{commit}
%endif

%build
%if %{without prebuilt}
export CARGO_HOME=%{_builddir}/cargo
export CARGO_TARGET_DIR=%{_builddir}/target
export CHILTUIPA_COMMIT=%{commit}
export CHILTUIPA_VERSION=%{version}
export RUSTFLAGS="--remap-path-prefix=%{_builddir}=."
# Fedora does not package cargo-about; the licence list of the crates linked is made here.
cargo install cargo-about --version 0.9.3 --locked --features cli --root %{_builddir}/tools
cargo build --release --locked -p chiltuipa -j %{_smp_build_ncpus}
%{_builddir}/tools/bin/cargo-about generate --locked --manifest-path chiltuipa/Cargo.toml \
  -c packaging/licenses/about.toml packaging/licenses/about.hbs -o THIRD-PARTY-LICENSES.txt
%{_builddir}/tools/bin/cargo-about generate --locked --manifest-path chiltuipa/Cargo.toml \
  -c packaging/licenses/about.toml --format json 2>/dev/null \
  | jq -r '[.licenses[].id] + ["MIT"] | unique | join(" AND ")' > expression.txt
if [ "$(cat expression.txt)" != "%{crate_licenses_default}" ]; then
  echo "WARNING: the licences of the crates changed to: $(cat expression.txt); update crate_licenses_default in the spec" >&2
fi
# The licence of Chilpa, from the checkout cargo made at the pinned commit.
cp "$(find "$CARGO_HOME/git/checkouts" -maxdepth 3 -name LICENSE -path '*/chilpa-*' | sort | head -n 1)" LICENSE.chilpa
%endif

%check
%if %{without prebuilt}
# The program starts, and knows its version and the commit it was built from.
%{_builddir}/target/release/chiltuipa --version | grep -Fx "chiltuipa %{version} (%{commit})"
%endif

%install
%if %{with prebuilt}
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/chiltuipa
install -Dm644 %{SOURCE4} %{buildroot}%{_docdir}/%{name}/README.md
d=%{_sourcedir}
for s in 16 32 48 64 128 256; do install -Dm644 $d/icon-$s.png %{buildroot}%{_datadir}/icons/hicolor/${s}x${s}/apps/io.github.chiltuipa.Chiltuipa.png; done
install -Dm644 $d/io.github.chiltuipa.Chiltuipa.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.chiltuipa.Chiltuipa.svg
install -Dm644 $d/io.github.chiltuipa.Chiltuipa.desktop %{buildroot}%{_datadir}/applications/io.github.chiltuipa.Chiltuipa.desktop
for f in LICENSE LICENSE.chilpa THIRD-PARTY-LICENSES.txt; do install -Dm644 %{_sourcedir}/$f %{buildroot}%{_licensedir}/%{name}/$f; done
%else
install -Dm755 %{_builddir}/target/release/chiltuipa %{buildroot}%{_bindir}/chiltuipa
install -Dm644 README.md %{buildroot}%{_docdir}/%{name}/README.md
d=packaging/desktop
for s in 16 32 48 64 128 256; do install -Dm644 $d/icons/$s.png %{buildroot}%{_datadir}/icons/hicolor/${s}x${s}/apps/io.github.chiltuipa.Chiltuipa.png; done
install -Dm644 $d/io.github.chiltuipa.Chiltuipa.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.chiltuipa.Chiltuipa.svg
install -Dm644 $d/io.github.chiltuipa.Chiltuipa.desktop %{buildroot}%{_datadir}/applications/io.github.chiltuipa.Chiltuipa.desktop
for f in LICENSE LICENSE.chilpa THIRD-PARTY-LICENSES.txt; do install -Dm644 $f %{buildroot}%{_licensedir}/%{name}/$f; done
%endif
strip --strip-unneeded %{buildroot}%{_bindir}/chiltuipa
# The program prints them itself. Through files and not a pipe, so a program that fails stops the build.
%{buildroot}%{_bindir}/chiltuipa --man > chiltuipa.1
for sh in bash zsh fish; do %{buildroot}%{_bindir}/chiltuipa --completion $sh > chiltuipa.$sh; done
install -Dm644 chiltuipa.1 %{buildroot}%{_mandir}/man1/chiltuipa.1
install -Dm644 chiltuipa.bash %{buildroot}%{_datadir}/bash-completion/completions/chiltuipa
install -Dm644 chiltuipa.zsh %{buildroot}%{_datadir}/zsh/site-functions/_chiltuipa
install -Dm644 chiltuipa.fish %{buildroot}%{_datadir}/fish/vendor_completions.d/chiltuipa.fish
desktop-file-validate %{buildroot}%{_datadir}/applications/io.github.chiltuipa.Chiltuipa.desktop

%files
%{_bindir}/chiltuipa
%{_mandir}/man1/chiltuipa.1*
%{_datadir}/bash-completion/completions/chiltuipa
%{_datadir}/zsh/site-functions/_chiltuipa
%{_datadir}/fish/vendor_completions.d/chiltuipa.fish
%{_datadir}/applications/io.github.chiltuipa.Chiltuipa.desktop
%{_datadir}/icons/hicolor/*/apps/io.github.chiltuipa.Chiltuipa.*
%doc %{_docdir}/%{name}/README.md
%dir %{_licensedir}/%{name}
%license %{_licensedir}/%{name}/LICENSE
%license %{_licensedir}/%{name}/LICENSE.chilpa
%license %{_licensedir}/%{name}/THIRD-PARTY-LICENSES.txt

%changelog
* Fri Dec 25 2026 aclater <105859+aclater@users.noreply.github.com> - 0.3.0-1
- Chilpa 0.1.6 (library version 72; an older library is raised once, after a question, with a copy kept). Song Swarm, servers, folders and information pages, playlists of servers, :open, sleep timer and loop, manual page and completions. See CHANGELOG.md.
* Fri Dec 25 2026 aclater <105859+aclater@users.noreply.github.com> - 0.2.0-1
- The first full release: home, playlists, ratings, settings, outputs and plugins pages, themes, mouse, screen reader mode.
* Thu Dec 24 2026 aclater <105859+aclater@users.noreply.github.com> - %{version}-%{release}
- Every build is 0.1.N, N the number of commits (packaging/version.sh); the commit is in "chiltuipa --version".
* Thu Dec 24 2026 aclater <105859+aclater@users.noreply.github.com> - 0.1.0-2
- Arrow keys, quit commands, key line, editions, empty-library hint.
* Thu Dec 24 2026 aclater <105859+aclater@users.noreply.github.com> - 0.1.0-1
- First package.
