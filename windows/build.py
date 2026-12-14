"""Build and package QuordleBot for Windows using only the Python standard library."""

from pathlib import Path
from shutil import copyfile
from subprocess import run
from zipfile import ZIP_DEFLATED, ZipFile


def main():
    root = Path(__file__).resolve().parents[1]
    target = root / "target"
    for command in ("test", "build"):
        run(["cargo", command, "--locked", "--release", "--target-dir", target],
            cwd=root, check=True)

    packages = target / "packages"
    packages.mkdir(exist_ok=True)
    exe = packages / "QuordleBot-Windows.exe"
    copyfile(target / "release" / "quordle-bot.exe", exe)
    archive = exe.with_suffix(".zip")
    with ZipFile(archive, "w", compression=ZIP_DEFLATED) as package:
        package.write(exe, exe.name)
        for path in ("README.md", "assets/robot.svg", "extension/manifest.json",
                     "extension/icon.png", "extension/extract.js",
                     "extension/popup.html", "extension/popup.js"):
            package.write(root / path, path)
    print(f"Package saved at {archive}")


if __name__ == "__main__":
    main()
