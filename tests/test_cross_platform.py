"""Verify cross-platform Linux companion, Android shell, and offline GUI assets."""
from __future__ import annotations

from pathlib import Path
import threading
import urllib.request

from scripts.sane_windows_linux import main as linux_main
from scripts.sane_windows_linux import start_companion_server

REPO_DIR = Path(__file__).resolve().parent.parent


def test_cross_platform_assets_and_android_shell() -> None:
    """Confirm relative asset paths, offline engine script, and Android shell exist."""
    html = (REPO_DIR / "gui" / "index.html").read_text(encoding="utf-8")
    assert "./theme.css" in html
    assert "./styles.css" in html
    assert "./offline_engine.js" in html
    assert "./app.js" in html
    assert (REPO_DIR / "gui" / "offline_engine.js").is_file()
    assert (REPO_DIR / "android" / "app" / "src" / "main" / "AndroidManifest.xml").is_file()
    assert (REPO_DIR / "android" / "app" / "src" / "main" / "java" / "org" / "dontkwo" / "sanewindows" / "MainActivity.java").is_file()


def test_linux_companion_self_test_and_routes() -> None:
    """Verify --self-test entrypoint and loopback HTTP serving of offline assets."""
    assert linux_main(["--self-test"]) == 0
    server, port = start_companion_server(0)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/offline_engine.js", timeout=5) as resp:
            assert resp.status == 200
            assert "SaneWindowsOffline" in resp.read().decode("utf-8")
        with urllib.request.urlopen(f"http://127.0.0.1:{port}/api/health", timeout=5) as resp:
            assert resp.status == 200
            assert "Linux Profile Companion" in resp.read().decode("utf-8")
    finally:
        server.shutdown()
        server.server_close()
