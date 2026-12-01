#!/usr/bin/env python3
"""Download the newest Suno clips of the signed-in account into a contest folder.

Runs the vendored radialmonster/suno-downloader console script in an Orca built-in browser
tab that is already signed in to suno.com. The folder picker is disabled so the script falls
back to plain browser downloads (Orca saves them to ~/Downloads); the files it produced are
then moved into --out and reported with their SHA-256.
"""

import argparse
import datetime
import hashlib
import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

VENDOR = Path(__file__).resolve().parent.parent / "vendor" / "suno-console-download.js"
# Browser-download mode suffixes every file name with the clip id: "<title> [<id>].<ext>".
OUTPUT_NAME = re.compile(r" \[[^\]/]+\]\.(mp3|wav|txt|jpg|png|webp)$")
PARTIAL_SUFFIXES = (".crdownload", ".download", ".part")
TERMINAL_PREFIXES = (
    "Done.",
    "Stopped",
    "Scan stopped",
    "Error:",
    "No songs found.",
    "Cancelled.",
    "Select at least",
)
EXIT_LOGIN = 3


def fail(message, code=1):
    print(json.dumps({"ok": False, "error": message}, ensure_ascii=False))
    sys.exit(code)


def configured_script(args):
    """The vendored script with its source-level options set and the folder picker disabled."""
    source = VENDOR.read_text(encoding="utf-8")
    options = {
        "FORMAT": json.dumps(args.format),
        "LIMIT": str(args.limit),
        "INCLUDE_LIBRARY": "true" if args.library else "false",
        "INCLUDE_WORKSPACE": "true",
        "INCLUDE_STEMS": "true" if args.stems else "false",
        "INCLUDE_INFO": "false" if args.no_info else "true",
        "INCLUDE_COVER": "true" if args.cover else "false",
    }
    for name, value in options.items():
        source, count = re.subn(
            rf"^(  const {name} = )[^;\n]+;", lambda m, v=value: m.group(1) + v + ";", source, flags=re.M
        )
        if count != 1:
            fail(f"vendored script has {count} definitions of {name}; update scripts/suno_download.py")
    disable_picker = (
        'Object.defineProperty(window, "showDirectoryPicker", '
        "{ value: undefined, configurable: true, writable: true });\n"
    )
    return disable_picker + source + '\n;"injected";\n'


def orca(*args):
    proc = subprocess.run(["orca", *args, "--json"], capture_output=True, text=True)
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError:
        fail(f"orca {args[0]} returned no JSON: {(proc.stderr or proc.stdout).strip()[:500]}")


def evaluate(page, expression):
    """(value, error_code) of one expression in the page; orca returns the value as a string."""
    out = orca("eval", "--page", page, "--expression", expression)
    if out.get("ok"):
        return out["result"].get("result"), None
    return None, (out.get("error") or {}).get("code") or "unknown"


def panel_state(page):
    value, code = evaluate(
        page,
        'JSON.stringify({status: document.getElementById("suno-dl-status")?.textContent ?? null,'
        ' credits: document.getElementById("suno-dl-credits")?.textContent ?? null})',
    )
    return (json.loads(value) if value else None), code


def downloads_snapshot(folder):
    return {p.name: p.stat().st_size for p in folder.iterdir() if p.is_file()}


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def settle(folder, before, timeout=120):
    """New finished output files in `folder` once their sizes stop changing."""
    deadline = time.monotonic() + timeout
    last = None
    while time.monotonic() < deadline:
        now = downloads_snapshot(folder)
        fresh = {n: s for n, s in now.items() if n not in before}
        partial = [n for n in fresh if n.endswith(PARTIAL_SUFFIXES)]
        if not partial and fresh == last:
            return sorted(n for n in fresh if OUTPUT_NAME.search(n))
        last = fresh
        time.sleep(3)
    fail(f"downloads in {folder} did not settle within {timeout}s")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--page", help="browserPageId of the signed-in suno.com tab (orca tab list --json)")
    parser.add_argument("--out", type=Path, help="destination folder, e.g. <contest>/assets/music/suno")
    parser.add_argument("--limit", type=int, required=True, help="newest N clips to download (at least 1)")
    parser.add_argument("--format", choices=["mp3", "wav", "both"], default="mp3")
    parser.add_argument("--allow-wav-conversion", action="store_true",
                        help="accept the downloader's WAV confirmation (a missing WAV may need conversion)")
    parser.add_argument("--stems", action="store_true", help="also download already-generated stems")
    parser.add_argument("--cover", action="store_true", help="also download the cover image")
    parser.add_argument("--no-info", action="store_true", help="skip the per-song .txt (prompt, lyrics, model)")
    parser.add_argument("--library", action="store_true",
                        help="also scan the library feed, which includes liked songs by other creators")
    parser.add_argument("--downloads-dir", type=Path, default=Path.home() / "Downloads")
    parser.add_argument("--timeout", type=int, default=1800, help="seconds to wait for the run")
    parser.add_argument("--log", type=Path, help="append one summary line to this file")
    parser.add_argument("--print-script", type=Path, help="write the configured script here and exit")
    args = parser.parse_args()

    if args.limit < 1:
        fail("--limit must be at least 1; downloading the whole account is not supported here")
    script = configured_script(args)
    if args.print_script:
        args.print_script.write_text(script, encoding="utf-8")
        print(json.dumps({"ok": True, "script": str(args.print_script)}))
        return
    if not args.page or not args.out:
        fail("--page and --out are required")
    wav = args.format in ("wav", "both")
    if wav and not args.allow_wav_conversion:
        fail("WAV runs ask for confirmation because a missing WAV may need conversion; "
             "pass --allow-wav-conversion to accept it")

    origin, code = evaluate(args.page, "location.hostname")
    if code or not str(origin).endswith("suno.com"):
        fail(f"page {args.page} is not a suno.com tab ({code or origin})")
    signed_in, code = evaluate(args.page, "!!(window.Clerk && window.Clerk.session)")
    if code or signed_in != "true":
        fail("suno.com tab is not signed in; sign in in that tab and rerun", EXIT_LOGIN)

    downloads = args.downloads_dir
    before = downloads_snapshot(downloads)
    _, code = evaluate(args.page, script)
    if code:
        fail(f"injecting the downloader failed: {code}")

    deadline = time.monotonic() + 60
    state = None
    while time.monotonic() < deadline:
        state, _ = panel_state(args.page)
        if state and state["credits"]:
            break
        time.sleep(1)
    if not state or state["status"] is None:
        fail("downloader panel did not appear")
    credits_before = state["credits"].strip()

    _, code = evaluate(args.page, 'document.getElementById("suno-dl-btn").click(); "started"')
    if code:
        fail(f"clicking Start failed: {code}")

    deadline = time.monotonic() + args.timeout
    status = ""
    while True:
        if time.monotonic() > deadline:
            evaluate(args.page, '[...document.querySelectorAll("#suno-bulk-downloader-panel button")]'
                                '.find(b => b.textContent === "Stop")?.click()')
            fail(f"run did not finish within {args.timeout}s; Stop was clicked. Last status: {status}")
        state, code = panel_state(args.page)
        if code and code.startswith("browser_dialog"):
            orca("dialog", "accept" if wav else "dismiss", "--page", args.page)
            continue
        if state and state["status"]:
            status = state["status"].strip()
            if status.startswith(TERMINAL_PREFIXES):
                break
        time.sleep(3)
    credits_after = (state.get("credits") or "").strip()

    names = settle(downloads, before)
    args.out.mkdir(parents=True, exist_ok=True)
    files, conflicts = [], []
    for name in names:
        src, dst = downloads / name, args.out / name
        digest = sha256(src)
        if dst.exists():
            if sha256(dst) == digest:
                src.unlink()
                files.append({"path": str(dst), "sha256": digest, "bytes": dst.stat().st_size, "existing": True})
            else:
                conflicts.append({"left": str(src), "existing": str(dst)})
            continue
        shutil.move(src, dst)
        files.append({"path": str(dst), "sha256": digest, "bytes": dst.stat().st_size})

    failed = re.search(r"(\d+) failed", status)
    ok = status.startswith("Done.") and (not failed or failed.group(1) == "0") and not conflicts
    summary = {
        "ok": ok,
        "status": status,
        "credits_before": credits_before,
        "credits_after": credits_after,
        "files": files,
        "conflicts": conflicts,
    }
    if args.log:
        stamp = datetime.datetime.now().astimezone().strftime("%Y-%m-%d %H:%M:%S %Z")
        first = status.splitlines()[0] if status else ""
        with args.log.open("a", encoding="utf-8") as f:
            f.write(f"{stamp}\t{args.out}\tsuno_download.py limit={args.limit} format={args.format}"
                    f"\t{first}\t{len(files)} files\n")
    print(json.dumps(summary, ensure_ascii=False, indent=2))
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
