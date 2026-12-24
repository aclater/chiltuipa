# The COPR source rpm. COPR runs "make -f .copr/Makefile srpm outdir=... spec=..." in a
# clone of this repository (package type SCM, build srpm with make_srpm, spec path
# packaging/rpm/chiltuipa.spec).
#
# Version scheme, in rpm order:
#   0.1.0-2                        the demo package, and every release: 0.1.1-1, 0.2.0-1 ...
#   0.1.0^YYYYMMDD.N.gSHA-1        every other build of main: N counts the commits, so the
#                                  version rises with each merge; a caret sorts above 0.1.0
#                                  and below 0.1.1.
# 0.1.0 is the version in chiltuipa/Cargo.toml, which a release commit sets to the release
# before it is tagged vX.Y.Z. A build of exactly that tag is the release itself.
#
# Installs git, tar and rpmbuild (the make_srpm chroot has none of them), and needs the full history of the clone for the commit count.

root := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/..)
outdir ?= $(root)
spec ?= $(root)/packaging/rpm/chiltuipa.spec

srpm:
	dnf -y install git-core rpm-build tar gzip
	cd $(root) && sh .copr/srpm.sh "$(outdir)" "$(spec)"

.PHONY: srpm
