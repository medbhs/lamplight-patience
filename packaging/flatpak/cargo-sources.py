#!/usr/bin/env python3
"""Lists every crate in Cargo.lock for flatpak-builder, which builds without network access."""
import json
import pathlib
import tomllib

here = pathlib.Path(__file__).resolve().parent
lock = tomllib.loads((here.parent.parent / "Cargo.lock").read_text())
sources = []
for crate in lock["package"]:
    if "checksum" not in crate:
        continue  # this project itself
    name = f'{crate["name"]}-{crate["version"]}'
    sources.append({
        "type": "archive", "archive-type": "tar-gzip", "sha256": crate["checksum"],
        "url": f'https://static.crates.io/crates/{crate["name"]}/{name}.crate', "dest": f"cargo/vendor/{name}",
    })
    sources.append({
        "type": "inline", "dest": f"cargo/vendor/{name}", "dest-filename": ".cargo-checksum.json",
        "contents": json.dumps({"package": crate["checksum"], "files": {}}),
    })
config = '[source.vendored]\ndirectory = "cargo/vendor"\n[source.crates-io]\nreplace-with = "vendored"\n'
sources.append({"type": "inline", "dest": ".cargo", "dest-filename": "config.toml", "contents": config})
(here / "cargo-sources.json").write_text(json.dumps(sources, indent=1))
print(f"{len(lock['package']) - 1} crates")
