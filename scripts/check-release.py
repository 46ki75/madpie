"""Check the lockstep version and the actual source packages, without uploading."""

import argparse
import io
import json
from pathlib import Path
import subprocess
import tarfile
from urllib.request import urlopen


def packaged_source(package):
    # Cargo regenerates the registry lockfile and may omit VCS info (e.g. SHA-256 repos).
    return {
        f.name: package.extractfile(f).read()
        for f in package
        if f.isfile() and f.name.partition("/")[2] not in ("Cargo.lock", ".cargo_vcs_info.json")
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="require this Git tag to match the workspace version")
    parser.add_argument("--verify-published", action="store_true",
                        help="compare source to the manually published crates")
    args = parser.parse_args()
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"]
    ))
    packages = {p["name"]: p for p in meta["packages"] if p["id"] in meta["workspace_members"]}
    cli = packages["madpie"]
    version = cli["version"]
    core_req = next(d["req"] for d in cli["dependencies"] if d["name"] == "madpie-core")
    if core_req not in (f"^{version}", f"={version}"):
        raise SystemExit(f"madpie-core dependency {core_req} must track workspace version {version}")
    if args.tag is not None and args.tag != f"v{version}":
        raise SystemExit(f"tag {args.tag!r} does not match workspace version v{version}")
    for name, pkg in packages.items():
        if pkg["version"] != version or pkg["publish"] != ["crates-io"]:
            raise SystemExit(f"{name} must publish to crates.io at version {version}")

    subprocess.run(["cargo", "publish", "--workspace", "--locked", "--dry-run"], check=True)
    # The dry run builds both packages but does not export the tarballs to target/package.
    subprocess.run(["cargo", "package", "--workspace", "--locked", "--no-verify"], check=True)
    for name in packages:
        prefix = f"{name}-{version}"
        archive = Path(meta["target_directory"], "package", f"{prefix}.crate")
        with tarfile.open(archive) as package:
            for filename in ("LICENSE-MIT", "LICENSE-APACHE"):
                if package.extractfile(f"{prefix}/{filename}").read() != Path(filename).read_bytes():
                    raise SystemExit(f"{archive}: {filename} differs from project license")
            if not package.getmember(f"{prefix}/README.md").size:
                raise SystemExit(f"{archive}: empty README.md")
            if args.verify_published:
                url = f"https://static.crates.io/crates/{name}/{prefix}.crate"
                with urlopen(url, timeout=30) as response:
                    payload = io.BytesIO(response.read())
                with tarfile.open(fileobj=payload, mode="r:gz") as published:
                    if packaged_source(published) != packaged_source(package):
                        raise SystemExit(f"{name}: published source does not match {archive}")
    print(f"Verified source packages for v{version}")


if __name__ == "__main__":
    main()
