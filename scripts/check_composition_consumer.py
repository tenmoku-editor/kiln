# SPDX-License-Identifier: Apache-2.0
"""Build the K3 examples as independent binaries outside the Kiln workspace."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    folder = args.directory.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    if any(folder.iterdir()):
        parser.error("the consumer directory must be empty")
    examples = root / "crates/kiln/examples"
    bins = folder / "src/bin"
    (bins / "support").mkdir(parents=True)
    for name in ("precision", "precision_manual", "temperature", "field_observations", "comparison",
                 "support/precision_entry"):
        shutil.copyfile(examples / f"{name}.rs", bins / f"{name}.rs")
    for name in ("Cargo.lock", "rust-toolchain.toml"):
        shutil.copyfile(root / name, folder / name)
    kiln = json.dumps(str(root / "crates/kiln"))
    (folder / "Cargo.toml").write_text(f"""[package]
name = "composition-consumer"
version = "0.1.0"
edition = "2024"

[workspace]

[dependencies]
kiln = {{ path = {kiln} }}
serde_json = "1"

[profile.dev]
incremental = false
debug = "line-tables-only"
split-debuginfo = "unpacked"
[profile.dev.package.gpui-pre]
opt-level = 3
[profile.dev.package.gpui-pre-platform]
opt-level = 3
[profile.dev.package.gpui-pre-sum-tree]
opt-level = 3
""", encoding="utf-8")
    print(folder, flush=True)
    flags = ["--offline"] if args.offline else []
    for command in (["build", "--bins"], ["test", "--bins", "--locked"]):
        subprocess.run(["cargo", *command, *flags], cwd=folder, check=True)


if __name__ == "__main__":
    main()
