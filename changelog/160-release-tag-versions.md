type: Changed
Release numbers: a release candidate tag `v0.2.0-rcN` builds as `0.2.0~rcN`, the tag `v0.2.0` as `0.2.0`, and builds after a release as `0.2.0.N`; repair releases are the tags `v0.2.1` and so on. The order is proved with rpm and dpkg and with a real `dnf upgrade` from 0.1.217.
