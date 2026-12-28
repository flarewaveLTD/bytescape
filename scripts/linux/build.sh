#!/bin/bash
# In the `build` image: test, then compile the x64 app. /in holds source.tgz, /target keeps the result.
set -euo pipefail
tar --warning=no-unknown-keyword -xzf /in/source.tgz -C /src
cargo test --locked --no-fail-fast -p bytescape-core -p bytescape-mcp
cargo build --release --locked --target x86_64-unknown-linux-gnu -p bytescape --features tauri/custom-protocol
