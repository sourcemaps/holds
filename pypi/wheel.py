"""wheel.py FOLDER OUT    makes the package for PyPI from the finished program in FOLDER (holds, cargo-holds, libz3.so). Publishes nothing.
There's no Python in it: the programs go where commands go, and the prover into lib/holds beside that, where `holds` looks for it."""
import base64, hashlib, json, sys, zipfile
from pathlib import Path

folder, out, home = Path(sys.argv[1]), Path(sys.argv[2]), Path(__file__).resolve().parent.parent
version = json.loads((home / "npm/package/package.json").read_text())["version"].replace("-pre.", "rc")  # Python writes 0.0.6-pre.1 as 0.0.6rc1
data, info, tag = f"holds-{version}.data", f"holds-{version}.dist-info", "py3-none-manylinux_2_30_x86_64"
metadata = f"""Metadata-Version: 2.4
Name: holds
Version: {version}
Summary: Checks short comments in your code, and says where they aren't true. Experimental, for Rust on Linux, with C and F# as a preview.
License-Expression: Apache-2.0
License-File: LICENSE
License-File: THIRD-PARTY-LICENSES.txt
Keywords: rust,static-analysis,refinement-types,effects,linter,verification
Classifier: Development Status :: 3 - Alpha
Classifier: Environment :: Console
Classifier: Operating System :: POSIX :: Linux
Classifier: Programming Language :: Rust
Classifier: Topic :: Software Development :: Quality Assurance
Project-URL: Source, https://github.com/sourcemaps/holds
Project-URL: Issues, https://github.com/sourcemaps/holds/issues
Requires-Python: >=3.7
Description-Content-Type: text/markdown

""" + (home / "README.md").read_text()
files = [(f"{data}/scripts/{one}", (folder / one).read_bytes(), 0o755) for one in ("holds", "cargo-holds")]
files += [(f"{data}/data/lib/holds/libz3.so", (folder / "libz3.so").read_bytes(), 0o644)]
files += [(f"{info}/licenses/{one}", (home / one).read_bytes(), 0o644) for one in ("LICENSE", "THIRD-PARTY-LICENSES.txt")]
files += [(f"{info}/METADATA", metadata.encode(), 0o644), (f"{info}/WHEEL", f"Wheel-Version: 1.0\nGenerator: holds\nRoot-Is-Purelib: false\nTag: {tag}\n".encode(), 0o644)]
record = "".join(f"{name},sha256={base64.urlsafe_b64encode(hashlib.sha256(text).digest()).rstrip(b'=').decode()},{len(text)}\n" for name, text, _ in files)
files.append((f"{info}/RECORD", (record + f"{info}/RECORD,,\n").encode(), 0o644))
out.mkdir(parents=True, exist_ok=True)
file = out / f"holds-{version}-{tag}.whl"
with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as new:
    for name, text, mode in files:
        one = zipfile.ZipInfo(name)  # always the same date, so the same program makes the same package
        one.compress_type, one.external_attr = zipfile.ZIP_DEFLATED, (0o100000 | mode) << 16
        new.writestr(one, text)
print(file, file.stat().st_size)
