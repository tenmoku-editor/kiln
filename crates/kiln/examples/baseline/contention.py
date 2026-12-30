#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Compare two scheduling policies in the same interactive_jobs executable."""
import argparse
import hashlib
import json
import os
import random
from pathlib import Path
import tempfile

import response


def trial(binary, policy, gaps_ms):
    os.environ["KILN_JOB_POLICY"] = policy
    workers = [[], []]
    with tempfile.TemporaryDirectory() as storage, tempfile.TemporaryFile(mode="w+") as output:
        samples = response.run(binary, storage, stdout=output, gaps_ms=gaps_ms)
        output.seek(0)
        for line in output:
            if line.startswith("progress "):
                _, index, ms, chunks = line.split()
                if int(ms) >= 3000:
                    workers[int(index)].append([int(ms), int(chunks)])
    rates = []
    for points in workers:
        if len(points) < 6 or points[-1][1] <= points[0][1]:
            raise RuntimeError("Both jobs must make sustained progress during input")
        rates.append(1000 * (points[-1][1] - points[0][1]) / (points[-1][0] - points[0][0]))
    return dict(policy=policy, samples_us=samples, progress=workers,
                chunks_per_second=round(sum(rates), 1))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--jitter", action="store_true",
                        help="use paired, seeded 60–140 ms pauses instead of 100 ms")
    args = parser.parse_args()
    binary = args.binary.resolve()
    print(json.dumps(dict(sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                          affinity=sorted(os.sched_getaffinity(0)))), flush=True)
    rng = random.Random(41)
    for n in range(5):
        gaps = [rng.randint(60, 140) for _ in range(30)] if args.jitter else [100] * 30
        for policy in (("busy", "paced") if n % 2 == 0 else ("paced", "busy")):
            row = trial(binary, policy, gaps)
            print(json.dumps(dict(trial=n + 1, gaps_ms=gaps, **row)), flush=True)


if __name__ == "__main__":
    main()
