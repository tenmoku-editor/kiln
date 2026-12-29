# SPDX-License-Identifier: Apache-2.0
"""Copy the Gallery recipe files into a standalone Kiln app and build it."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="empty directory for the consumer")
    parser.add_argument("--check", action="store_true", help="check without linking")
    parser.add_argument("--offline", action="store_true", help="use cached dependencies")
    args = parser.parse_args()

    root = Path(__file__).resolve().parent.parent
    folder = args.directory.resolve()
    folder.mkdir(parents=True, exist_ok=True)
    if any(folder.iterdir()):
        parser.error("the consumer directory must be empty")

    src = folder / "src"
    src.mkdir()
    kiln = json.dumps((root / "crates/kiln").as_posix(), ensure_ascii=False)
    (folder / "Cargo.toml").write_text(
        '[package]\nname = "gallery-recipe-consumer"\nversion = "0.1.0"\nedition = "2024"\n'
        f"\n[dependencies]\nkiln = {{ path = {kiln} }}\n"
        "\n[workspace]\n",
        encoding="utf-8",
    )
    shutil.copyfile(root / "Cargo.lock", folder / "Cargo.lock")
    shutil.copyfile(root / "rust-toolchain.toml", folder / "rust-toolchain.toml")
    shutil.copyfile(root / "scripts/gallery_consumer.rs", src / "main.rs")
    recipes = root / "crates/kiln/examples/gallery/pages/recipes"
    for name in ("button.rs", "checkbox.rs", "switch.rs", "segmented.rs"):
        shutil.copyfile(recipes / name, src / name)
    print(folder, flush=True)

    command = ["cargo", "check" if args.check else "build"]
    if args.offline:
        command.append("--offline")
    subprocess.run(command, cwd=folder, check=True)
    subprocess.run([*command, "--locked"], cwd=folder, check=True)


if __name__ == "__main__":
    main()
