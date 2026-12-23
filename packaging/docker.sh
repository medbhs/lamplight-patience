#!/bin/sh
# Runs a command in the release build image: packaging/docker.sh cargo test
# Output goes to target/docker, owned by you.
set -eu
cd "$(dirname "$0")/.."
docker build -q -t lamplight-build - < packaging/Dockerfile > /dev/null
mkdir -p target/docker/home
exec docker run --rm --init --user "$(id -u):$(id -g)" -v "$PWD:/work" \
    -e HOME=/work/target/docker/home -e CARGO_HOME=/work/target/docker/cargo -e CARGO_TARGET_DIR=/work/target/docker \
    -e SLINT_BACKEND -e CARGO_TERM_COLOR lamplight-build "$@"
