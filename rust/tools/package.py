"""Stage a wdvx release archive from a built binary and optional Windows FFmpeg."""

import argparse
from pathlib import Path
import shutil
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("platform", choices=["linux-x64", "linux-arm64", "windows-x64"])
parser.add_argument("edition", choices=["wdvx", "wdvx-lite"])
parser.add_argument("binary", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("--ffmpeg", type=Path)
args = parser.parse_args()

windows = args.platform == "windows-x64"
if (args.ffmpeg is not None) != (windows and args.edition == "wdvx"):
    parser.error("Pass --ffmpeg for the Windows Complete package only")

source = Path(__file__).resolve().parents[1]
output = args.output.resolve()
output.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as directory:
    package = Path(directory) / args.edition
    package.mkdir()
    executable = package / (args.edition + (".exe" if windows else ""))
    shutil.copyfile(args.binary, executable)
    executable.chmod(0o755)
    for file in ("LICENSE", "NOTICE", "README.md"):
        shutil.copyfile(source / file, package / file)
    (package / "assets").mkdir()
    shutil.copyfile(source / "assets/wdvx.png", package / "assets/wdvx.png")
    shutil.copyfile(source / "assets/LUCIDE-LICENSE.txt", package / "assets/LUCIDE-LICENSE.txt")
    if args.edition == "wdvx":
        shutil.copyfile(source / "assets/INTER-LICENSE.txt", package / "assets/INTER-LICENSE.txt")
    if not windows:
        shutil.copyfile(source / "asoundrc-wdvx", package / "asoundrc-wdvx")
    if args.ffmpeg:
        for file in ("bin/ffmpeg.exe", "NOTICE.txt", "COPYING.FFmpeg", "COPYING.LAME"):
            if not (args.ffmpeg / file).is_file():
                parser.error(f"Missing Windows FFmpeg file: {file}")
        shutil.copytree(args.ffmpeg, package / "ffmpeg")
    archive = shutil.make_archive(
        str(output / f"{args.edition}-{args.platform}"),
        "zip" if windows else "gztar",
        root_dir=directory,
        base_dir=args.edition,
    )
    print(archive)
