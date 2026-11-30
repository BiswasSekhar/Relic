"""Pack public web output for Relic, without running the supplied app."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import stat
import sys
import zipfile


# The host rejects larger packages, and the install helper rejects a larger manifest.
MAX_BYTES = 128 * 1024 * 1024  # Applies to the archive and to its unpacked contents.
MAX_MEMBERS = 8192  # Includes relic.json.
MAX_MANIFEST_BYTES = 64 * 1024


def linked(path):
    attributes = getattr(path.lstat(), "st_file_attributes", 0)
    return path.is_symlink() or bool(attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def collect(source):
    if linked(source):
        raise ValueError(f"Use a regular input instead of a link: {source}")
    if source.is_file() and source.suffix.lower() in {".html", ".htm"}:
        return [(source, "index.html")]
    if not source.is_dir() or not (source / "index.html").is_file():
        raise ValueError("Choose a standalone HTML file or a built folder containing index.html.")

    files = []
    seen = set()
    def raise_walk_error(error):
        raise error

    for parent, folders, names in os.walk(source, onerror=raise_walk_error):
        for name in folders + names:
            path = Path(parent) / name
            relative = path.relative_to(source).as_posix()
            folded = relative.casefold()
            if folded in seen:
                raise ValueError(f"Ambiguous filename: {relative}")
            seen.add(folded)
            if (name.startswith(".") or name.casefold() in {"node_modules", "package.json"}
                    or path.suffix.lower() in {".pem", ".key", ".pfx", ".p12"}
                    or linked(path)):
                raise ValueError(f"Stage only public build assets; check {relative}")
            if (re.search(r'[<>:"/\\|?*\x00-\x1f]', name) or name.endswith((" ", "."))
                    or re.fullmatch(r"(?i:con|prn|aux|nul|com[1-9]|lpt[1-9])", name.split(".")[0])):
                raise ValueError(f"Filename is not portable: {relative}")
            if name in names:
                if not path.is_file():
                    raise ValueError(f"Expected a regular file: {relative}")
                files.append((path, relative))
    return sorted(files, key=lambda item: item[1])


def pack(args):
    if not re.fullmatch(r"[a-z][a-z0-9-]{0,63}", args.id) or not args.name.strip():
        raise ValueError("Supply a lowercase app ID (1-64 letters, digits or hyphens, starting with a letter) and a display name.")
    source = args.source.absolute()
    output = args.output.absolute()
    if output.suffix.lower() != ".relic" or source.resolve() in output.resolve().parents:
        raise ValueError("Choose an output ending in .relic outside the input.")
    files = collect(source)
    manifest = {"formatVersion": 1, "id": args.id, "name": args.name.strip(), "entry": "web/index.html"}
    if args.summary_feed:
        manifest["summaryFeed"] = True
    icon = args.icon
    if icon is None and source.is_dir():
        icon = next((source / n for n in ("icon.png", "favicon.png") if (source / n).is_file()), None)
    if icon is not None:
        if linked(icon) or not icon.is_file() or icon.stat().st_size > 1024 * 1024:
            raise ValueError("Choose a regular PNG icon up to 1 MiB.")
        with icon.open("rb") as stream:
            header = stream.read(24)
        width = int.from_bytes(header[16:20], "big")
        height = int.from_bytes(header[20:24], "big")
        if header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR" or width != height or not 16 <= width <= 256:
            raise ValueError("Use a square PNG icon between 16 and 256 pixels.")
        relative = next((name for path, name in files if path.resolve() == icon.resolve()), None)
        if relative is None:
            relative = "relic-app-icon.png"
            if any(name.casefold() == relative for _, name in files):
                raise ValueError("A build asset already uses relic-app-icon.png; use that file as the icon or rename it.")
            files.append((icon, relative))
        manifest["icon"] = "web/" + relative
    manifest_bytes = json.dumps(manifest, ensure_ascii=False).encode("utf-8")
    if len(manifest_bytes) > MAX_MANIFEST_BYTES:
        raise ValueError("Use a shorter display name. The app manifest exceeds 64 KiB.")
    if len(files) >= MAX_MEMBERS:
        raise ValueError(f"A Relic app holds at most {MAX_MEMBERS - 1} web files; this one has {len(files)}.")
    too_large = "A Relic app and its package must each stay within 128 MiB."
    if len(manifest_bytes) + sum(path.stat().st_size for path, _ in files) > MAX_BYTES:
        raise ValueError(too_large)
    with output.open("xb") as handle:
        try:
            with zipfile.ZipFile(handle, "w", zipfile.ZIP_DEFLATED) as archive:
                # The host identifies a build by its byte digest. Keep metadata reproducible.
                archive.writestr(zipfile.ZipInfo("relic.json"), manifest_bytes, compress_type=zipfile.ZIP_DEFLATED)
                for path, relative in files:
                    with path.open("rb") as asset, archive.open("web/" + relative, "w") as entry:
                        shutil.copyfileobj(asset, entry)
            # Files can change while being copied, and incompressible data grows when zipped.
            unpacked = sum(info.file_size for info in archive.infolist())
            if unpacked > MAX_BYTES or handle.seek(0, os.SEEK_END) > MAX_BYTES:
                raise ValueError(too_large)
        except BaseException:
            handle.close()
            output.unlink()
            raise
    print(f"Packaged {len(files)} web file(s) in {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--id", required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--icon", type=Path, help="Square PNG logo, 16–256 pixels")
    parser.add_argument("--summary-feed", action="store_true", help="Enable user-selected JSON summary files")
    try:
        pack(parser.parse_args())
    except (OSError, ValueError, zipfile.LargeZipFile) as exc:
        sys.exit(str(exc))
