# 配布用の実行ファイルと、使っている部品の著作権表示を dist/ に作り、OS ごとの圧縮ファイルにまとめる。
# 使い方: python tools/build_release.py   (Windows では Windows 版と Linux 版、Linux では Linux 版だけを作る)
import io, json, os, re, shutil, subprocess, sys, tarfile, zipfile
from pathlib import Path
BASE = Path(__file__).resolve().parent.parent; R, D = BASE/"renderer", BASE/"dist"; D.mkdir(exist_ok=True)
run = lambda *c, **k: subprocess.run(c, cwd=R, check=True, **k)
text = lambda *c: run(*c, capture_output=True, encoding="utf-8").stdout
T = {"x86_64-unknown-linux-musl": ("tokiwa-render", "tokiwa-render-linux-x64")}
if sys.platform == "win32": T["x86_64-pc-windows-msvc"] = ("tokiwa-render.exe", "tokiwa-render.exe")
# 実行ファイルにビルド環境のパスを含めない
home = Path(os.environ.get("CARGO_HOME", Path.home()/".cargo")); sysroot = Path(text("rustc", "--print", "sysroot").strip())
env = dict(os.environ, RUSTFLAGS=" ".join(f"--remap-path-prefix={a}={b}" for a, b in ((Path.home(), "~"), (home, "cargo"), (sysroot, "rust"), (BASE, "."))))
for t, (a, b) in T.items():
    run("cargo", "build", "--release", "--locked", "--target", t, env=env)
    shutil.copyfile(R/"target"/t/"release"/a, D/b); data = (D/b).read_bytes()
    left = [p for p in (str(Path.home()), str(BASE)) if any(q.encode() in data for q in (p, p.replace("\\", "/")))]
    if left: sys.exit(f"{b} にビルド環境のパスが残っています: {left}")
    (D/b).chmod(0o755); print(b, len(data), "バイト")
# 実行ファイルに組み込まれる部品の著作権表示を集める
used = {m.groups() for t in T for m in re.finditer(r"^(\S+) v(\S+)", text("cargo", "tree", "-e", "normal", "--prefix", "none", "--target", t), re.M)}
out = ["This file lists the third-party software contained in the executable.\n"]; miss = []
for p in sorted(json.loads(text("cargo", "metadata", "--format-version", "1", "--locked"))["packages"], key=lambda p: p["name"]):
    if (p["name"], p["version"]) not in used or p["source"] is None: continue
    f = [f for f in sorted(Path(p["manifest_path"]).parent.iterdir()) if re.match(r"(?i)(licen[sc]e|copying|unlicense|notice|copyright)", f.name) and f.is_file()]
    f = [x for x in f if re.search(r"(?i)mit", x.name)] + [x for x in f if re.search(r"(?i)notice|copyright|unicode|third", x.name)] or f
    if not f: miss.append(p["name"])
    out += [f"{'='*80}\n{p['name']} {p['version']}  ({p['license']})\n{p['repository'] or ''}\n{'='*80}", *(x.read_text(encoding="utf-8", errors="replace").strip()+"\n" for x in f)]
lib = next(iter(sorted(sysroot.glob("share/doc/**/COPYRIGHT-library.html"))), None)
if lib: shutil.copyfile(lib, D/"LICENSES-rust-std.html"); out.append("The Rust standard library (including musl libc in the Linux build): see LICENSES-rust-std.html\n")
else: miss.append("Rust 標準ライブラリ")
(D/"THIRD_PARTY_LICENSES.txt").write_text("\n".join(out), encoding="utf-8", newline="\n"); print("部品", len(used)-1, "個", "表示が見つからないもの:", miss or "なし")
# 圧縮ファイルにまとめる
DOCS = [(BASE/n, n) for n in ("README.md", "LICENSE", "LICENSE-CHARACTER.md", "sample/cues.json", "sample/preview.png")] + [(D/n, n) for n in ("THIRD_PARTY_LICENSES.txt", "LICENSES-rust-std.html") if (D/n).exists()]
for a, b in T.values():
    files = [(D/b, a), *DOCS]
    if a.endswith(".exe"):
        o = D/"2DPresenter-windows-x64.zip"
        with zipfile.ZipFile(o, "w", zipfile.ZIP_DEFLATED) as z: [z.write(f, n) for f, n in files]
    else:
        o = D/"2DPresenter-linux-x64.tar.gz"
        with tarfile.open(o, "w:gz") as t:
            for f, n in files:
                i = tarfile.TarInfo(n); i.size = f.stat().st_size; i.mtime = int(f.stat().st_mtime); i.mode = 0o755 if n == a else 0o644; t.addfile(i, io.BytesIO(f.read_bytes()))
    print(o.name, o.stat().st_size, "バイト")
