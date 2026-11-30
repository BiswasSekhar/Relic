"""Install through the local Relic host and verify its Start entry or Finder launcher."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile


def install_macos(package):
    """Select and verify the exact build through the installed macOS host."""
    candidates = [Path.home() / "Applications/Relic.app", Path("/Applications/Relic.app")]
    host = next((p / "Contents/MacOS/relic-opener" for p in candidates
                 if (p / "Contents/MacOS/relic-opener").is_file()), None)
    if host is None:
        raise ValueError("Install Relic.app in ~/Applications or /Applications first. See MACOS.md in the source repository.")
    with zipfile.ZipFile(package) as archive:
        entry = archive.getinfo("relic.json")
        if entry.file_size > 65536:
            raise ValueError("Invalid Relic manifest size.")
        manifest = json.loads(archive.read(entry))
    app_id = manifest["id"]
    if not isinstance(app_id, str) or not re.fullmatch(r"[a-z][a-z0-9-]{0,63}", app_id):
        raise ValueError("Invalid Relic app ID.")
    digest = hashlib.sha256(package.read_bytes()).hexdigest()
    subprocess.run([str(host), "--install", str(package)], check=True)
    versions = Path.home() / "Library/Application Support/Relic/Apps" / ("app-" + app_id)
    record = json.loads((versions / "app.json").read_text())
    expected = versions / (digest + ".relic")
    launcher = Path(record.get("launcher", ""))
    if (record.get("current") != digest or not expected.is_file()
            or hashlib.sha256(expected.read_bytes()).hexdigest() != digest
            or launcher.parent != Path.home() / "Applications/Relic Apps"):
        raise ValueError("This build is not installed. An update may have been declined.")
    import plistlib
    info = plistlib.loads((launcher / "Contents/Info.plist").read_bytes())
    config = json.loads((launcher / "Contents/Resources/launcher.json").read_text())
    if (info.get("CFBundleIdentifier") != "app.relic.artifact." + app_id
            or config != {"id": app_id, "package": None}):
        raise ValueError("The installed launcher does not select this app.")
    subprocess.run(["/usr/bin/codesign", "--verify", "--deep", "--strict", str(launcher)], check=True)
    print(f"Verified Finder launcher: {launcher}")


def install(package):
    if sys.platform == "darwin":
        return install_macos(package)
    if sys.platform != "win32":
        raise ValueError("Desktop installation requires local Windows or macOS. Deliver the .relic download here.")
    local = Path(os.environ["LOCALAPPDATA"])
    host = local / "Programs" / "Relic" / "Relic.exe"
    if not host.is_file():
        raise ValueError("Install the Relic Windows host first, then open the .relic file.")
    with zipfile.ZipFile(package) as archive:
        entry = archive.getinfo("relic.json")
        if entry.file_size > 65536:
            raise ValueError("Invalid Relic manifest size.")
        manifest = json.loads(archive.read(entry))
        app_id = manifest["id"]
        if not isinstance(app_id, str) or not re.fullmatch(r"[a-z][a-z0-9-]{0,63}", app_id):
            raise ValueError("Invalid Relic app ID.")
    with package.open("rb") as source:
        digest = hashlib.sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    versions = local / "Relic" / "Apps" / ("app-" + app_id)
    expected = versions / (digest.hexdigest() + ".relic")
    subprocess.run([str(host), "--install", str(package)], check=True)
    # The host can exit normally after the user declines an update. Check the actual shortcut.
    label = app_id.capitalize()
    if re.fullmatch(r"CON|PRN|AUX|NUL|(?:COM|LPT)[0-9]", label, re.I):
        label += " (Relic)"
    script = """
$ErrorActionPreference = 'Stop'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) ('Relic Apps\\' + $env:RELIC_VERIFY_LABEL + '.lnk')
if (!(Test-Path -LiteralPath $shortcut -PathType Leaf)) { exit 1 }
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
if ($link.TargetPath -ne $env:RELIC_VERIFY_HOST) { exit 1 }
if ($link.Arguments -ceq $env:RELIC_VERIFY_BY_ID) { exit 0 }
if ($link.Arguments.Trim('"') -eq $env:RELIC_VERIFY_PACKAGE) { exit 3 }
exit 1
"""
    powershell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    verified = subprocess.run(
        [str(powershell), "-NoProfile", "-NonInteractive", "-Command", script],
        env={**os.environ, "RELIC_VERIFY_LABEL": label, "RELIC_VERIFY_PACKAGE": str(expected),
             "RELIC_VERIFY_BY_ID": "--run " + app_id, "RELIC_VERIFY_HOST": str(host)},
    )
    # A shortcut that launches by ID selects whichever build app.json names.
    # An earlier host instead stores the package path in the shortcut.
    selected = verified.returncode == 3
    if verified.returncode == 0:
        record = json.loads((versions / "app.json").read_text(encoding="utf-8"))
        selected = isinstance(record, dict) and record.get("current") == digest.hexdigest()
    if not selected or not expected.is_file():
        raise ValueError("This build is not selected in Start. An update may have been declined.")
    print(f"Verified in Start > Relic Apps > {label}")
    if verified.returncode == 3:
        print("This Relic host is out of date, so updates will not keep saved data. Run Relic setup again.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    try:
        install(parser.parse_args().package.resolve(strict=True))
    except (OSError, ValueError, KeyError, zipfile.BadZipFile, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
