"""Prepare the GitHub Terminal installer and its universal Mac release payload."""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile


def package(app, output, tag):
    root = Path(__file__).resolve().parents[1]
    app = app.resolve(strict=True)
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", tag):
        raise ValueError("Use a GitHub release tag without slashes or whitespace.")
    subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", str(app)], check=True)
    architectures = subprocess.check_output(["/usr/bin/lipo", "-archs", str(app / "Contents/MacOS/relic-opener")], text=True).split()
    if not {"x86_64", "arm64"}.issubset(architectures):
        raise ValueError("Build and sign the universal app before packaging this release.")
    source = (root / "bin/install-macos.sh").read_text()
    if source.count("__RELIC_RELEASE_TAG__") != 1:
        raise ValueError("Expected one release-tag placeholder in the bootstrap script.")
    output = output.absolute()
    if output.exists():
        raise FileExistsError(f"Choose a fresh release output directory: {output}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".relic-release-", dir=output.parent) as temporary:
        release = Path(temporary) / "release"
        release.mkdir()
        archive = release / "relic-macos-universal.tar.gz"
        staged = Path(temporary) / "payload"
        staged.mkdir()
        shutil.copytree(app, staged / "Relic.app", symlinks=True)
        shutil.copytree(root / "skills/relic", staged / "skills/relic", symlinks=True,
                        ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        shutil.copy2(root / "host/setup-macos.sh", staged / "setup-macos.sh")
        shutil.copy2(root / "LICENSE", staged / "LICENSE")
        for member in staged.rglob("*"):
            if (member.is_symlink() or not (member.is_file() or member.is_dir())
                    or any(c in str(member.relative_to(staged)) for c in "\n\r\\")):
                raise ValueError(f"Unsupported release payload entry: {member}")
        with tarfile.open(archive, "w:gz", format=tarfile.PAX_FORMAT) as tar:
            def metadata(info):
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                return info
            for name in ["Relic.app", "skills", "setup-macos.sh", "LICENSE"]:
                tar.add(staged / name, arcname=name, filter=metadata)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        (release / (archive.name + ".sha256")).write_text(f"{digest}  {archive.name}\n")
        bootstrap = release / "install-macos.sh"
        bootstrap.write_text(source.replace("__RELIC_RELEASE_TAG__", tag))
        bootstrap.chmod(bootstrap.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        subprocess.run(["/bin/bash", "-n", str(bootstrap)], check=True)
        release.rename(output)
    print(f"Prepared Mac release {tag}: {output.resolve()}")
    print("After publishing these three assets to that GitHub release:")
    print(f"curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/{tag}/install-macos.sh | /bin/bash")



if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", type=Path, default=Path(__file__).resolve().parent / "target/universal-apple-darwin/release/bundle/macos/Relic.app")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--tag", required=True)
    args = parser.parse_args()
    package(args.app, args.output, args.tag)
