"""Build, verify, and package a native madpie release archive."""

import argparse
from itertools import islice
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parent.parent
CLI_MANIFEST = Path("crates/madpie/Cargo.toml")
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index#"
LICENSE_FILES = ("LICENSE-MIT", "LICENSE-APACHE")
NOTICES = "THIRD-PARTY-NOTICES.txt"
MPL_CRATE = "option-ext@0.2.0"
SEMVER = r"\d+\.\d+\.\d+(?:-[a-zA-Z0-9-]+(?:\.[a-zA-Z0-9-]+)*)?(?:\+[a-zA-Z0-9-]+(?:\.[a-zA-Z0-9-]+)*)?"
COPYRIGHT = r"(?i)\b(?:copyright[ \t]+(?:\(c\)|©)[ \t]+[^\s<\[]|copyright[ \t]+[0-9]{4}\b|SPDX-FileCopyrightText:[ \t]+\S)[^\n]*"
LICENSE_MARKERS = {
    "MIT": ("permission is hereby granted", "the software is provided"),
    "Apache-2.0": ("version 2.0", "terms and conditions"),
    "MPL-2.0": ("mozilla public license", "distribution of executable form"),
    "Unicode-3.0": ("unicode license v3", "copyright and permission notice"),
    "Zlib": ("this software is provided", "origin of this software"),
}

# These crates omit the applicable project license from their crates.io packages.
# Keep exact versions (and upstream revisions where available) so upgrades are reviewed.
UPSTREAM_NOTICES = {
    "sea-orm-macros@2.0.4": (
        "Copyright (c) 2023 Seafire Software Limited",
        "https://github.com/SeaQL/sea-orm/blob/db40a19a7bde7be8e1c4b346b1b70d72e87f0245/LICENSE-MIT",
    ),
    "sea-orm-migration@2.0.4": (
        "Copyright (c) 2023 Seafire Software Limited",
        "https://github.com/SeaQL/sea-orm/blob/db40a19a7bde7be8e1c4b346b1b70d72e87f0245/LICENSE-MIT",
    ),
    "sea-query-derive@1.0.0": (
        "Copyright (c) 2020 Tsang Hao Fung",
        "https://github.com/SeaQL/sea-query/blob/f4f75ea470ce25572f3d3c856d6ebf1b10d6f62f/LICENSE-MIT",
    ),
    "sea-query-sqlx@0.9.1": (
        "Copyright (c) 2020 Tsang Hao Fung",
        "https://github.com/SeaQL/sea-query/blob/24986a26992729e235e9078abd7e1b9407471837/LICENSE-MIT",
    ),
    "sea-schema-derive@0.3.0": (
        "Copyright (c) 2020 Tsang Hao Fung (SeaSchema project)",
        "https://github.com/SeaQL/sea-schema/blob/67d496fb194531de78334d84158f5525c7f1df07/LICENSE-MIT",
    ),
    # No separate copyright notice was published with these versions.
    "sea-bae@0.2.2": ("Cargo.toml author: David Pedersen",),
    "winsplit@0.1.0": ("Cargo.toml author: Chip Senkbeil",),
}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def output(*command, **options):
    return subprocess.check_output(command, encoding="utf-8", **options)


def build(target, binary_name):
    results = output(
        "cargo", "build", "--release", "--locked", "-p", "madpie", "--target", target,
        "--message-format=json-render-diagnostics",
    )
    packages = {}
    executables = []
    sqlite = []
    for raw in results.splitlines():
        result = json.loads(raw)
        package = result.get("package_id", "")
        if result["reason"] == "compiler-artifact":
            manifest = Path(result["manifest_path"])
            if package.startswith(CRATES_IO):
                packages[package.removeprefix(CRATES_IO)] = manifest.parent
            else:
                require(manifest in (ROOT / CLI_MANIFEST, ROOT / "crates/madpie-core/Cargo.toml"),
                        f"unreviewed non-crates.io dependency: {package}")
            executable = result.get("executable")
            if executable and manifest == ROOT / CLI_MANIFEST and result["target"]["name"] == "madpie":
                executables.append(Path(executable))
        elif result["reason"] == "build-script-executed" and package.startswith(CRATES_IO + "libsqlite3-sys@"):
            out_dir = Path(result["out_dir"])
            link_dirs = {Path(path.removeprefix("native=")) for path in result["linked_paths"]}
            if ("static=sqlite3" in result["linked_libs"]
                    and out_dir in link_dirs
                    and any((out_dir / name).is_file() for name in ("libsqlite3.a", "sqlite3.lib"))):
                sqlite.append(package.removeprefix(CRATES_IO))
    require(len(executables) == 1 and executables[0].name == binary_name,
            "expected exactly one madpie executable from cargo")
    require(len(sqlite) == 1 and sqlite[0] in packages, "expected one statically bundled SQLite library")
    return executables[0], packages, sqlite[0]


def sqlite_notice(package, source):
    with (source / "sqlite3/sqlite3.h").open(encoding="utf-8") as header:
        version = re.search(r'^#define SQLITE_VERSION\s+"([0-9.]+)"', header.read(32768), re.M)
    with (source / "sqlite3/sqlite3.c").open(encoding="utf-8") as amalgamation:
        blessing = re.search(
            r"\*\* The author disclaims copyright.*?\n(?=\*{3,})", amalgamation.read(4096), re.S,
        )
    require(version and blessing, "bundled SQLite version or public domain notice not found")
    return (
        f"SQLite {version[1]} is bundled by {label(package)}. The SQLite C library is in the public domain.\n"
        "https://www.sqlite.org/copyright.html\n\n"
        + "\n".join(line.removeprefix("**").lstrip() for line in blessing[0].splitlines())
    )


def label(package):
    return package.replace("@", " ", 1)


def normalized(text):
    return " ".join(text.split())


def copyright_supplements(source, license_texts):
    # cargo-about may substitute generic SPDX text or miss standalone notices and
    # embedded license headers. Preserve complete blocks, including permission text.
    known = normalized("\n".join(license_texts))
    supplements = set()
    directories = [source]
    if (source / "LICENSES").is_dir():
        directories.append(source / "LICENSES")
    for directory in directories:
        for file in directory.iterdir():
            if not file.is_file():
                continue
            name = file.name.upper()
            standalone = name.startswith(("COPYRIGHT", "NOTICE"))
            if standalone or directory != source or name.startswith(("LICENSE", "LICENCE", "COPYING")):
                text = file.read_text(encoding="utf-8-sig").strip()
                additional_copyright = any(normalized(line) not in known for line in re.findall(COPYRIGHT, text))
                if text and (standalone or additional_copyright) and normalized(text) not in known:
                    supplements.add(text)
    known = normalized("\n".join((known, *supplements)))
    comment = r"[ \t]*(?://+|/\*|\*(?!/))[ \t]?"
    for file in (source / "src").rglob("*.rs"):
        with file.open(encoding="utf-8", errors="replace") as stream:
            header = "".join(islice(stream, 256))
        for block in re.findall(rf"(?m)(?:^{comment}[^\n]*\n)+", header):
            text = re.sub(rf"(?m)^{comment}", "", block).strip()
            if any(normalized(line) not in known for line in re.findall(COPYRIGHT, text)):
                supplements.add(text)
    return supplements


def render_notices(entries, packages, sqlite):
    sections = ["THIRD-PARTY NOTICES FOR MADPIE\n\n"
                "License texts are grouped by identical text. Listed crates can include build inputs."]
    texts = {package: [] for package in packages}
    canonical = set()
    mpl = set()
    for entry in entries:
        applicable = sorted({p.removeprefix(CRATES_IO) for p in entry["packages"] if p.startswith(CRATES_IO)}
                            & packages.keys())
        if not applicable:
            continue
        license_id = entry["id"]
        text = entry["text"].replace("\r\n", "\n").strip()
        flat = normalized(text).lower()
        require(license_id in LICENSE_MARKERS and all(marker in flat for marker in LICENSE_MARKERS[license_id]),
                f"missing or unexpected {license_id} text for {', '.join(applicable)}")
        if not entry["from_file"]:
            canonical.update(applicable)
            text = text.replace("Copyright (c) <year> <copyright holders>\n\n", "")
        if license_id == "MPL-2.0":
            mpl.update(applicable)
        for package in applicable:
            texts[package].append(text)
        sections.append(f"{license_id}: {', '.join(map(label, applicable))}\n\n{text}")
    missing = sorted(package for package, licenses in texts.items() if not licenses)
    require(packages and not missing, f"cargo-about did not cover build dependencies: {', '.join(missing)}")
    option_ext = {package for package in packages if package.startswith("option-ext@")}
    require(mpl == option_ext <= {MPL_CRATE}, "unreviewed option-ext/MPL dependency")
    if mpl:
        name, version = MPL_CRATE.split("@")
        sections.append(f"{label(MPL_CRATE)} — MPL-2.0 Source Code Form\n\n"
                        f"https://static.crates.io/crates/{name}/{name}-{version}.crate")

    supplemental = {}
    for package, source in sorted(packages.items()):
        notices = copyright_supplements(source, texts[package])
        if package in UPSTREAM_NOTICES:
            notices.add("\n".join(UPSTREAM_NOTICES[package]))
        require(package not in canonical or notices, f"review missing upstream license or copyright: {package}")
        for notice in notices:
            supplemental.setdefault(notice, []).append(label(package))
    for text, names in sorted(supplemental.items(), key=lambda item: (item[1], item[0])):
        sections.append(f"Additional packaged or upstream notices: {', '.join(names)}\n\n{text}")
    sections.append(sqlite_notice(sqlite, packages[sqlite]))
    return "\n\n===============================================================================\n\n".join(sections) + "\n"


def create_archive(path, staging, names, windows):
    if windows:
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
            for name in names:
                archive.write(staging / name, f"{staging.name}/{name}")
    else:
        with tarfile.open(path, "w:gz") as archive:
            for name in names:
                archive.add(staging / name, arcname=f"{staging.name}/{name}", recursive=False)


def verify_archive(path, staging, destination, names, windows, version):
    expected = {f"{staging.name}/{name}" for name in names}
    if windows:
        with zipfile.ZipFile(path) as archive:
            members = archive.infolist()
            require(len(members) == len(expected) and {m.filename for m in members} == expected
                    and all(stat.S_IFMT(m.external_attr >> 16) in (0, stat.S_IFREG) for m in members),
                    "unexpected ZIP contents")
            archive.extractall(destination)
    else:
        with tarfile.open(path, "r:gz") as archive:
            members = archive.getmembers()
            require(len(members) == len(expected) and {m.name for m in members} == expected
                    and all(m.isfile() for m in members), "unexpected tarball contents")
            archive.extractall(destination, members, filter="data")
    extracted = destination / staging.name
    for name in names:
        require((extracted / name).read_bytes() == (staging / name).read_bytes(),
                f"archive content mismatch: {name}")
    version_output = output(extracted.resolve() / names[0], "--version", cwd=extracted, timeout=30).strip()
    require(version_output == f"madpie {version}", f"unexpected extracted binary version: {version_output!r}")


def package_release(version, target):
    require(Path.cwd() == ROOT, "run from the repository root")
    require(re.fullmatch(SEMVER, version, re.ASCII), "VERSION must be a Cargo version without a leading v")
    native = re.search(r"^host: (\S+)$", output("rustc", "-vV"), re.M)
    require(native and target == native[1] and re.fullmatch(r"[a-zA-Z0-9_-]+", target),
            f"TARGET {target!r} must match the native Rust host ({native[1] if native else 'unknown'})")
    for name in LICENSE_FILES:
        require(Path(name).read_text(encoding="utf-8").strip(), f"missing content in root {name}")
    windows = os.name == "nt"
    binary = "madpie.exe" if windows else "madpie"
    executable, packages, sqlite = build(target, binary)
    names = (binary, *LICENSE_FILES, NOTICES)
    base = f"madpie-{version}-{target}"
    archive_name = base + (".zip" if windows else ".tar.gz")
    dist = Path("dist")
    dist.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".package-", dir=dist) as work:
        work = Path(work)
        generated = work / "cargo-about.json"
        subprocess.run([
            "cargo-about", "generate", "--locked", "--fail", "--target", target,
            "--manifest-path", CLI_MANIFEST, "--config", "about.toml", "-o", generated, "about.hbs",
        ], check=True)
        notices = render_notices(json.loads(generated.read_text(encoding="utf-8")), packages, sqlite)
        staging = work / base
        staging.mkdir()
        shutil.copy2(executable, staging / binary)
        for name in LICENSE_FILES:
            shutil.copyfile(name, staging / name)
        (staging / NOTICES).write_bytes(notices.encode("utf-8"))
        archive = work / archive_name
        create_archive(archive, staging, names, windows)
        verify_archive(archive, staging, work / "extracted", names, windows, version)
        archive.replace(dist / archive_name)
    print(f"Verified and created {dist / archive_name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", metavar="VERSION")
    parser.add_argument("target", metavar="TARGET")
    args = parser.parse_args()
    try:
        package_release(args.version, args.target)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"package-release: {error}")


if __name__ == "__main__":
    main()
