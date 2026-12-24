#!/bin/bash
# The system libraries chilpa-api's sound outputs are built against (Ubuntu 24.04, x86-64 and ARM).
set -euo pipefail
sudo apt-get update -qq
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
    cmake nasm clang libclang-dev tmux pkg-config libasound2-dev libpulse-dev libpipewire-0.3-dev \
    libdbus-1-dev libssl-dev libsqlite3-dev libjack-jackd2-dev
