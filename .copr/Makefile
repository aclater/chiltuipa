# The COPR source rpm. COPR runs "make -f .copr/Makefile srpm outdir=... spec=..." in a
# clone of this repository (package type SCM, build srpm with make_srpm, spec path
# packaging/rpm/chiltuipa.spec).
#
# Version scheme, in rpm order:
#   0.1.0-2                        the demo package, which users have installed
#   B^YYYYMMDD.N.gSHA-1            every build of main: B is the last release tag reachable from the
#                                  commit (0.1.0 while there is none), N counts the commits, so the
#                                  version rises with each merge; a caret sorts above B and below
#                                  the next release
#   0.1.1-1, 0.2.0-1 ...           a build of exactly a vX.Y.Z tag is the release itself; the tag must be
#                                  above 0.1.0 and equal to the version in chiltuipa/Cargo.toml
#
# Installs git, tar and rpmbuild (the make_srpm chroot has none of them), and needs the full history of the clone for the commit count.

root := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/..)
outdir ?= $(root)
spec ?= $(root)/packaging/rpm/chiltuipa.spec

srpm:
	dnf -y install git-core rpm-build tar gzip
	cd $(root) && sh .copr/srpm.sh "$(outdir)" "$(spec)"

.PHONY: srpm
