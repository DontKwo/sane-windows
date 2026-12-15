"""Capture README screenshots from the built app with Playwright and installed Edge."""

from __future__ import annotations

import argparse
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from playwright.sync_api import sync_playwright

REPO_DIR = Path(__file__).resolve().parent.parent
STATIC_SHOTS = [("01_main", "dark", 1440, 900), ("03_main_light", "light", 1440, 900), ("05_main_narrow", "dark", 360, 800)]


def free_port() -> int:
    """Return a free loopback port."""
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def wait_for_port(port: int, timeout_s: float = 15.0) -> None:
    """Poll loopback port until SaneWindowsHost accepts connections."""
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                return
        except OSError:
            time.sleep(0.2)
    raise RuntimeError(f"SaneWindowsHost did not listen on port {port} within {timeout_s}s")


def capture(exe: Path, out_dir: Path) -> int:
    """Start the app headless in an isolated workspace and capture five PNGs."""
    out_dir.mkdir(parents=True, exist_ok=True)
    port = free_port()
    url = f"http://127.0.0.1:{port}/"
    with tempfile.TemporaryDirectory(prefix="sw-shots-ws-") as ws_dir:
        ws_path = Path(ws_dir)
        for name in ("config.yaml", "setup.ps1", "setup_duplicate_tab.ps1", "clean-storage.ps1", "check-tooling.ps1"):
            src = REPO_DIR / name
            if src.is_file():
                shutil.copy2(src, ws_path / name)
        proc = subprocess.Popen(
            [str(exe.resolve()), "--headless-server", str(port), f"--workspace={ws_dir}"]
        )
        try:
            wait_for_port(port, timeout_s=15.0)
            with sync_playwright() as pw:
                browser = pw.chromium.launch(channel="msedge")
                for name, scheme, width, height in STATIC_SHOTS:
                    page = browser.new_page(viewport={"width": width, "height": height}, color_scheme=scheme)
                    page.goto(url)
                    page.locator(".setting-row").first.wait_for()
                    page.screenshot(path=str(out_dir / f"{name}.png"))
                    page.close()
                page = browser.new_page(viewport={"width": 1440, "height": 900}, color_scheme="dark")
                page.goto(url)
                page.get_by_test_id("tweaks.preview_btn").click()
                page.locator("#tweaksDiffCard").wait_for(timeout=120000)
                page.locator("#tweaksDiffCard").scroll_into_view_if_needed()
                page.screenshot(path=str(out_dir / "02_plan.png"))
                page.get_by_test_id("tabs.cleanup").click()
                page.get_by_test_id("cleanup.scan_btn").click()
                page.locator("#statusBanner").filter(has_text="Scan complete").wait_for(timeout=300000)
                page.screenshot(path=str(out_dir / "04_cleanup.png"))
                browser.close()
        finally:
            proc.kill()
    return 5


def main() -> int:
    """Parse arguments and capture the screenshots."""
    parser = argparse.ArgumentParser(description="Capture Sane Windows screenshots.")
    parser.add_argument("--out-dir", type=Path, default=REPO_DIR / "assets" / "screenshots")
    parser.add_argument("--exe", type=Path, default=REPO_DIR / "build" / "SaneWindows-Windows.exe")
    args = parser.parse_args()
    sys.stdout.write(f"Saved {capture(args.exe, args.out_dir)} screenshots to {args.out_dir}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
