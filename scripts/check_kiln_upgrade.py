# SPDX-License-Identifier: Apache-2.0
"""Rehearse upgrading and rolling back a Git-pinned standalone Kiln app."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tomllib

ROLLBACK = "79e5d76e7f5bfabc0f846ade5805a998ce0078ab"
CANDIDATE = "e36b1b54c40516749d29f095c7d02a6f816a20eb"

MANIFEST = """[package]
name = "kiln-upgrade-consumer"
version = "0.1.0"
edition = "2024"

[workspace]

[dependencies]
kiln = {{ {pin}, features = ["test-support"] }}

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
"""


def git(directory, *args):
    return subprocess.check_output(["git", "-C", str(directory), *args])


def pin(url, commit):
    return f"git = {json.dumps(url)}, rev = {json.dumps(commit)}"


def lock_source(url, commit):
    return f"git+{url}?rev={commit}#{commit}"


def git_lock(lockfile, workspace_packages, url, commit):
    """Seed a cold Git checkout from an already resolved path lock."""
    packages_written = set()

    def add_source(match):
        header, name, version = match.group(0, 1, 2)
        if (name, version) not in workspace_packages:
            return header
        packages_written.add((name, version))
        return header + f'source = "{lock_source(url, commit)}"\n'

    result = re.sub(
        r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"\n',
        add_source,
        lockfile,
    )
    if packages_written != workspace_packages:
        raise ValueError("Could not seed every Kiln package in the consumer lockfile")
    return result


def check_git_pin(lock, workspace_packages, url, commit):
    packages = tomllib.loads(lock)["package"]
    git_packages = {
        (package["name"], package["version"]): package["source"]
        for package in packages
        if package.get("source", "").startswith("git+")
    }
    expected = {
        package: lock_source(url, commit) for package in workspace_packages
    }
    if git_packages != expected:
        raise ValueError(f"Unexpected Git dependencies at {commit}: {git_packages}")


def rehearse(root, directory, rollback, candidate):
    mirror = directory / "kiln-source"
    checkout = directory / "rollback-source"
    consumer = directory / "consumer"
    consumer.mkdir()
    git(root, "clone", "--quiet", "--shared", "--no-checkout", "--", str(root), str(mirror))
    git(mirror, "worktree", "add", "--quiet", "--detach", str(checkout), rollback)
    url = mirror.as_uri()

    manifest = consumer / "Cargo.toml"
    lock = consumer / "Cargo.lock"
    source = consumer / "src" / "lib.rs"
    source.parent.mkdir()
    shutil.copyfile(root / "scripts/kiln_upgrade_consumer.rs", source)
    original_source = source.read_bytes()
    lock.write_bytes(git(mirror, "show", f"{rollback}:Cargo.lock"))
    (consumer / "rust-toolchain.toml").write_bytes(
        git(mirror, "show", f"{rollback}:rust-toolchain.toml")
    )

    env = os.environ.copy()
    registry = Path(env.get("CARGO_HOME") or Path.home() / ".cargo") / "registry"
    if not registry.is_dir():
        raise ValueError(f"Cargo registry cache is missing: {registry}")
    cargo_home = directory / "cargo-home"
    cargo_home.mkdir()
    (cargo_home / "registry").symlink_to(registry.resolve(), target_is_directory=True)
    env.update(CARGO_HOME=str(cargo_home), CARGO_NET_OFFLINE="true")
    if env.get("CARGO_TARGET_DIR"):
        env["CARGO_TARGET_DIR"] = str(Path(env["CARGO_TARGET_DIR"]).resolve())
    # Restrict any initial fetch to the local Git URL. Registry dependency
    # metadata is already pinned and cached before these two commands run.
    fetch_env = dict(
        env,
        CARGO_NET_OFFLINE="false",
        CARGO_NET_GIT_FETCH_WITH_CLI="false",
        CARGO_HTTP_PROXY="http://127.0.0.1:1",
        CARGO_NET_RETRY="0",
    )

    def cargo(*args, command_env=env, capture=False):
        return subprocess.run(
            ["cargo", *args], cwd=consumer, env=command_env, check=True,
            stdout=subprocess.PIPE if capture else None,
        ).stdout

    rust_info = subprocess.check_output(["rustc", "-vV"], cwd=consumer, env=env, text=True)
    host = next(line.removeprefix("host: ") for line in rust_info.splitlines() if line.startswith("host: "))
    metadata = ["metadata", "--format-version", "1", "--filter-platform", host]

    manifest.write_text(
        MANIFEST.format(pin=f"path = {json.dumps(str(checkout / 'crates/kiln'))}"),
        encoding="utf-8",
    )
    resolved = json.loads(cargo(*metadata, "--offline", capture=True))
    package_set = {
        (package["name"], package["version"])
        for package in resolved["packages"]
        if Path(package["manifest_path"]).is_relative_to(checkout)
    }
    if not any(name == "kiln" for name, _ in package_set):
        raise ValueError("The path seed did not resolve Kiln")
    path_lock = lock.read_text(encoding="utf-8")

    for revision in (rollback, candidate):
        manifest.write_text(MANIFEST.format(pin=pin(url, revision)), encoding="utf-8")
        lock.write_text(git_lock(path_lock, package_set, url, revision), encoding="utf-8")
        cargo(*metadata, "--locked", command_env=fetch_env, capture=True)

    # Start with the old pin and a valid consumer lockfile. Cargo itself
    # updates the lockfile for the two subsequent pin changes.
    lock.write_text(git_lock(path_lock, package_set, url, rollback), encoding="utf-8")
    results = {}
    baseline_lock = None
    for stage, revision in (("before", rollback), ("upgrade", candidate), ("rollback", rollback)):
        print(f"{stage}: {revision}", flush=True)
        manifest.write_text(MANIFEST.format(pin=pin(url, revision)), encoding="utf-8")
        if stage != "before":
            cargo("update", "--offline", "-p", "kiln")
        lock_text = lock.read_text(encoding="utf-8")
        check_git_pin(lock_text, package_set, url, revision)
        if stage == "before":
            baseline_lock = lock_text
        if stage == "upgrade":
            if lock_text == baseline_lock:
                raise ValueError("Updating the pin did not change the lockfile")
            unchanged_sources = lock_text.replace(
                lock_source(url, candidate), lock_source(url, rollback)
            )
            if unchanged_sources != baseline_lock:
                raise ValueError("The upgrade changed lockfile entries beyond the Kiln source pin")
        if stage == "rollback" and lock_text != baseline_lock:
            raise ValueError("Rollback did not restore the initial lockfile")

        test = "tests::public_app_command_keyboard_and_menu"
        output = cargo("test", "--offline", "--locked", "--lib", "--",
                       "--exact", test, "--format=pretty", "--color=never", capture=True)
        if f"test {test} ... ok" not in output.decode().splitlines():
            raise RuntimeError(f"{stage} did not run the consumer test: {output!r}")
        if source.read_bytes() != original_source:
            raise ValueError("The consumer source changed during the rehearsal")
        shutil.copyfile(lock, directory / f"Cargo.{stage}.lock")
        shutil.copyfile(manifest, directory / f"Cargo.{stage}.toml")
        results[stage] = {
            "revision": revision,
            "lockfile": f"Cargo.{stage}.lock",
            "test": "public_app_command_keyboard_and_menu passed",
        }

    report = {
        "host": host,
        "consumer_source_sha256": hashlib.sha256(original_source).hexdigest(),
        "kiln_packages": sorted(name for name, _ in package_set),
        "registry_dependencies_unchanged": True,
        "rollback_lockfile_identical": True,
        "stages": results,
    }
    (directory / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Evidence saved to {directory / 'report.json'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="empty directory for the rehearsal")
    parser.add_argument("--rollback", default=ROLLBACK)
    parser.add_argument("--candidate", default=CANDIDATE)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    directory = args.directory.resolve()
    directory.mkdir(parents=True, exist_ok=True)
    if any(directory.iterdir()):
        parser.error("the rehearsal directory must be empty")
    rollback = git(root, "rev-parse", "--verify", "--end-of-options", args.rollback + "^{commit}").decode().strip()
    candidate = git(root, "rev-parse", "--verify", "--end-of-options", args.candidate + "^{commit}").decode().strip()
    if rollback == candidate:
        parser.error("the candidate and rollback revisions must differ")
    rehearse(root, directory, rollback, candidate)


if __name__ == "__main__":
    main()
