# Builds the deb on the oldest system it has to run on, so that its glibc
# is the oldest of them (Ubuntu 24.04: 2.39; Debian 13 has 2.41).
FROM docker.io/library/ubuntu:24.04
ARG RUST=1.100.0
ENV DEBIAN_FRONTEND=noninteractive RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN apt-get update && apt-get -y install --no-install-recommends build-essential pkg-config clang libclang-dev cmake nasm libasound2-dev libpipewire-0.3-dev libpulse-dev libjack-jackd2-dev libdbus-1-dev libssl-dev libsqlite3-dev curl ca-certificates git perl dpkg-dev lintian && rm -rf /var/lib/apt/lists/*
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain $RUST && rustc --version
