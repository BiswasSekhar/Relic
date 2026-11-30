"""Register the installed Mac host and install the local Claude Code and Codex skills."""
from pathlib import Path
import subprocess
import sys


def main():
    if sys.platform != "darwin":
        raise SystemExit("Run this setup on macOS.")
    root = Path(__file__).resolve().parents[1]
    bundle = next((p for p in [Path.home() / "Applications/Relic.app", Path("/Applications/Relic.app")]
                   if (p / "Contents/MacOS/relic-opener").is_file()), None)
    if bundle is None:
        raise SystemExit("Install Relic.app into ~/Applications or /Applications first.")
    subprocess.run(["/bin/bash", str(root / "host/setup-macos.sh"), "--app", str(bundle),
                    "--skills", str(root / "skills/relic"), "--no-open"], check=True)


if __name__ == "__main__":
    main()
