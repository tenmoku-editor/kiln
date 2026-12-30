#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Exercise both precision implementations and compare rendered content."""
import argparse
import json
from pathlib import Path
import subprocess
import sys


def capture(binary):
    runner = Path(__file__).with_name("precision_native.sh")
    result = subprocess.run(["bash", str(runner), str(binary)], check=True,
                            stdout=subprocess.PIPE, text=True)
    print(result.stdout, file=sys.stderr, end="")
    return Path(result.stdout.splitlines()[0].removeprefix("Precision captures in "))


def rgb(path):
    return subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(path),
                                    "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bin", type=Path, help="folder containing precision and precision_manual")
    args = parser.parse_args()
    recipe = capture(args.bin / "precision")
    manual = capture(args.bin / "precision_manual")
    counts = {}
    for frame in sorted(recipe.glob("*.png")):
        a, b = rgb(frame), rgb(manual / frame.name)
        if not a or len(a) != len(b):
            raise ValueError(f"Unexpected frame size for {frame.name}")
        counts[frame.stem] = sum(x != y for x, y in zip(a, b))
    print(json.dumps(counts, indent=2))
    if len(counts) != 14 or any(counts.values()):
        sys.exit("Expected 14 matching precision captures. Inspect the two capture folders.")


if __name__ == "__main__":
    main()
