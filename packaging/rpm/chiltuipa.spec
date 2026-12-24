%global debug_package %{nil}
# The dependencies are the ones rpm finds in the program itself.
Name:           chiltuipa
Version:        0.1.0
Release:        2%{?dist}
Summary:        Unofficial terminal interface for Chilpa (unfinished prototype)
License:        %{crate_licenses}
URL:            https://github.com/aclater/chiltuipa
Obsoletes:      chilpa-tui < 0.1.1
Provides:       chilpa-tui = %{version}-%{release}
Source0:        chiltuipa
Source1:        LICENSE
Source2:        LICENSE.chilpa
Source3:        THIRD-PARTY-LICENSES.txt
Source4:        README.md

%description
An unofficial, unfinished prototype of a terminal interface for the Chilpa
music player, written with AI agents. It is not made or endorsed by the
Chilpa project. It has its own program name, chiltuipa, and shares no file
with the Chilpa packages.

%prep

%build

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/chiltuipa
strip --strip-unneeded %{buildroot}%{_bindir}/chiltuipa
install -Dm644 %{SOURCE4} %{buildroot}%{_docdir}/%{name}/README.md
for f in LICENSE LICENSE.chilpa THIRD-PARTY-LICENSES.txt; do install -Dm644 %{_sourcedir}/$f %{buildroot}%{_licensedir}/%{name}/$f; done

%files
%{_bindir}/chiltuipa
%doc %{_docdir}/%{name}/README.md
%dir %{_licensedir}/%{name}
%license %{_licensedir}/%{name}/LICENSE
%license %{_licensedir}/%{name}/LICENSE.chilpa
%license %{_licensedir}/%{name}/THIRD-PARTY-LICENSES.txt

%changelog
* Thu Dec 24 2026 aclater <105859+aclater@users.noreply.github.com> - 0.1.0-2
- Arrow keys, quit commands, key line, editions, empty-library hint.
* Thu Dec 24 2026 aclater <105859+aclater@users.noreply.github.com> - 0.1.0-1
- First demo package.
