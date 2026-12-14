#!/usr/bin/python3
"""Prepare private Rust sources/sysroot from Ubuntu's versioned packages."""
from pathlib import Path
import shutil
import sys

root = Path.cwd()
work = root / "debian/.rust-build"
if work.exists():
    shutil.rmtree(work)
work.mkdir()
system = Path("/usr/lib/rust-1.93")
source = system / "lib/rustlib/src/rust"
for required in (source / "library/windows_targets/Cargo.toml", source / "vendor"):
    if not required.exists():
        sys.exit(f"Missing packaged Rust source: {required}")
private = work / "sysroot"
rustlib = private / "lib/rustlib"
rustlib.mkdir(parents=True)
# Host tools/proc macros still use the distro's native standard library.
# Symlink every host-arch std the distro package ships, not a hardcoded
# triple, so the private sysroot also works on arm64 buildds.
for entry in (system / "lib/rustlib").iterdir():
    if entry.is_dir() and entry.name not in ("src", "etc"):
        (rustlib / entry.name).symlink_to(entry.resolve(), target_is_directory=True)
library = rustlib / "src/rust/library"
shutil.copytree(source / "library", library, symlinks=True)
manifest = library / "std/Cargo.toml"
text = manifest.read_text()
# Ubuntu's pruning patch removes this dependency, but ships its sources.
if 'dependencies.windows-targets]' in text:
    sys.exit("Rust source packaging changed: review the Windows restoration")
text += '\n[target.\'cfg(any(windows, target_os = "cygwin"))\'.dependencies.windows-targets]\npath = "../windows_targets"\n'
manifest.write_text(text)
# A directory-source union: do not modify either checksummed vendor tree.
vendor = work / "vendor"
vendor.mkdir()
for parent in (source / "vendor", root / "vendor"):
    for crate in parent.iterdir():
        if crate.is_dir():
            destination = vendor / crate.name
            if destination.exists():
                sys.exit(f"Vendor directory name collision: {crate.name}; review dependencies")
            destination.symlink_to(crate.resolve(), target_is_directory=True)
(work / "source.toml").write_text('[source.vendored-sources]\ndirectory = "' + vendor.as_posix() + '"\n')
# The native PAM-module build resolves crates offline through the plain
# vendored-sources config; regenerate it when preparing a source package
# from a tree that has not vendored yet.
config = root / ".cargo/config.toml"
if not config.exists():
    config.parent.mkdir(parents=True, exist_ok=True)
    config.write_text(
        '[source.crates-io]\nreplace-with = "vendored-sources"\n\n'
        '[source.vendored-sources]\ndirectory = "vendor"\n'
    )
# Use rustc's public --sysroot flag, not Cargo's internal source override.
wrapper = work / "rustc"
wrapper.write_text('#!/bin/sh\nexec /usr/lib/rust-1.93/bin/rustc --sysroot "' + private.as_posix() + '" "$@"\n')
wrapper.chmod(0o755)
