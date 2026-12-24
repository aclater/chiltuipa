%global debug_package %{nil}
# The dependencies are the ones rpm finds in the program itself.
Name:           chilpa-tui
Version:        0.1.0
Release:        1%{?dist}
Summary:        Unofficial terminal frontend for Chilpa (unfinished prototype)
License:        %{crate_licenses}
URL:            https://github.com/aclater/chilpa-tui
Source0:        chilpa-tui
Source1:        LICENSE
Source2:        LICENSE.chilpa
Source3:        THIRD-PARTY-LICENSES.txt
Source4:        README.md

%description
An unofficial, unfinished prototype of a terminal frontend for the Chilpa
music player, written with AI agents. It is not made or endorsed by the
Chilpa project. It has its own program name, chilpa-tui, and shares no file
with the Chilpa packages.

%prep

%build

%install
install -Dm755 %{SOURCE0} %{buildroot}%{_bindir}/chilpa-tui
install -Dm644 %{SOURCE4} %{buildroot}%{_docdir}/%{name}/README.md

%files
%{_bindir}/chilpa-tui
%doc %{_docdir}/%{name}/README.md
%license %{SOURCE1} %{SOURCE2} %{SOURCE3}

%changelog
* Thu Dec 24 2026 aclater <105859+aclater@users.noreply.github.com> - 0.1.0-1
- First demo package.
