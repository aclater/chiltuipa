order: 300
risk: A package does not install, run or remove cleanly
test: Install, run, remove and upgrade proofs on fresh Fedora, Debian and Ubuntu; the Flatpak; the plain archive
where: `packaging/proof/prove.sh` and `packaging/prove-flatpak.sh`, run by hand before a release
state: partial: exist as scripts, not yet a CI gate ([releasing](https://github.com/chiltuipa/chiltuipa/blob/main/docs/releasing.md))
