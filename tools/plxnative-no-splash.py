"""Set the webOS launch flags in the verified PlxNative 0.10.1 IPK."""

import gzip
import hashlib
import io
import json
import sys
import tarfile
from pathlib import Path

OFFICIAL_SHA256 = "759a52f4b30f432659aca69ed8eb29c6535d00731eee15463a0cfc318bc78fac"
MANIFEST = "usr/palm/applications/com.beb.plxnative/appinfo.json"


def without_splash(payload):
    output = io.BytesIO()
    found = False
    with tarfile.open(fileobj=io.BytesIO(payload), mode="r:gz") as source:
        with tarfile.open(fileobj=output, mode="w") as target:
            for entry in source:
                file = source.extractfile(entry) if entry.isfile() else None
                if entry.name.removeprefix("./") == MANIFEST:
                    if found or file is None:
                        raise ValueError("Unexpected PlxNative application manifest")
                    info = json.load(file)
                    if (info.get("id"), info.get("version"), info.get("type")) != ("com.beb.plxnative", "0.10.1", "native"):
                        raise ValueError("Unexpected PlxNative application identity")
                    info["noSplashOnLaunch"] = True
                    info["spinnerOnLaunch"] = False
                    info.pop("splashBackground", None)
                    manifest = (json.dumps(info, ensure_ascii=False, indent=2) + "\n").encode()
                    entry.size = len(manifest)
                    file = io.BytesIO(manifest)
                    found = True
                target.addfile(entry, file)
    if not found:
        raise ValueError("The IPK did not contain the PlxNative manifest")
    return gzip.compress(output.getvalue(), mtime=0)


def prepare(source, destination):
    data = source.read_bytes()
    if hashlib.sha256(data).hexdigest() != OFFICIAL_SHA256:
        raise ValueError("The source IPK does not match the official PlxNative 0.10.1 checksum")
    output = bytearray(data[:8])
    offset = 8
    while offset < len(data):
        header = data[offset:offset + 60]
        size = int(header[48:58])
        payload = data[offset + 60:offset + 60 + size]
        if header[:16].strip().rstrip(b"/") == b"data.tar.gz":
            payload = without_splash(payload)
        output.extend(header[:48] + str(len(payload)).encode().ljust(10) + header[58:])
        output.extend(payload)
        if len(payload) % 2:
            output.extend(b"\n")
        offset += 60 + size + size % 2
    with destination.open("xb") as package:
        package.write(output)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("Usage: plxnative-no-splash.py <official IPK> <new IPK>")
    prepare(Path(sys.argv[1]), Path(sys.argv[2]))
