"""Browser tests for the Sane Windows GUI. Every mutating API call is stubbed."""

from __future__ import annotations

import json
import os
import re
import shutil
import socket
import subprocess
import time
import urllib.request
from collections.abc import Iterator
from pathlib import Path

import pytest
from playwright.sync_api import Browser, Page, Route, expect, sync_playwright

REPO_DIR = Path(__file__).resolve().parent.parent.parent
EXE = Path(os.environ.get("SANE_WINDOWS_EXE", REPO_DIR / "build" / "SaneWindows-Windows.exe"))
SHOT_DIR = os.environ.get("SANE_WINDOWS_SHOT_DIR", "")

PLAN = {
    "isAdmin": False,
    "windowsBuild": 26100,
    "changes": [
        {
            "category": "explorer",
            "setting": "show_file_extensions",
            "description": "Show file extensions in Explorer",
            "target": "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\HideFileExt",
            "current": "1",
            "desired": "0",
            "reversible": True,
        },
        {
            "category": "ui_debloat",
            "setting": "remove_bloatware_apps",
            "description": "Remove pre-installed promotional apps",
            "target": "",
            "current": "2 installed",
            "desired": "Remove 2 apps",
            "reversible": False,
        },
    ],
    "skipped": [{"setting": "privacy.disable_telemetry", "reason": "Requires Administrator elevation"}],
}

SCAN = {
    "ok": True,
    "totalSize": "1.50 GB",
    "output": "Found 3 cleanable target(s).",
    "items": [
        {"id": "pip-cache", "name": "pip Download Cache", "category": "Package cache", "sizeBytes": 1610612736,
         "sizeLabel": "1.50 GB", "effect": "Packages are downloaded again when needed.", "risk": "low",
         "isCommand": False, "selected": True},
        {"id": "docker-prune", "name": "Docker System Prune", "category": "Containers", "sizeBytes": 0,
         "sizeLabel": "Unknown until run", "effect": "Deletes all stopped containers.", "risk": "review",
         "isCommand": True, "selected": False},
        {"id": "wsl-shutdown", "name": "WSL2 Virtual Machine Shutdown", "category": "System", "sizeBytes": 0,
         "sizeLabel": "Unknown until run", "effect": "Stops every running WSL distribution.", "risk": "review",
         "isCommand": True, "selected": False},
    ],
}


def free_port() -> int:
    """Return the port from SANE_WINDOWS_TEST_PORT or a free loopback port."""
    if os.environ.get("SANE_WINDOWS_TEST_PORT"):
        return int(os.environ["SANE_WINDOWS_TEST_PORT"])
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


@pytest.fixture(scope="module")
def base_url(tmp_path_factory: pytest.TempPathFactory) -> Iterator[str]:
    """Start the host against a workspace that holds config.yaml and no scripts."""
    if not EXE.is_file():
        pytest.fail(f"Build the app first: {EXE} not found")
    workspace = tmp_path_factory.mktemp("workspace")
    shutil.copy(REPO_DIR / "config.yaml", workspace / "config.yaml")
    port = free_port()
    proc = subprocess.Popen([str(EXE), "--headless-server", str(port), f"--workspace={workspace}"])
    url = f"http://127.0.0.1:{port}/"
    deadline = time.time() + 15
    while time.time() < deadline:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.5):
                break
        except OSError:
            time.sleep(0.2)
    yield url
    proc.kill()
    proc.wait(timeout=10)


@pytest.fixture(scope="module")
def browser() -> Iterator[Browser]:
    """Launch installed Microsoft Edge headless."""
    with sync_playwright() as pw:
        instance = pw.chromium.launch(channel="msedge")
        yield instance
        instance.close()


def stub_api(page: Page, calls: list[dict[str, str]], preview: dict[str, object] | None = None) -> None:
    """Fulfil every script-running endpoint in the browser and record the calls."""
    answers: dict[str, dict[str, object]] = {
        "/api/setup/preview": preview if preview is not None else {"ok": True, "output": "plan", "plan": PLAN},
        "/api/setup/apply": {"ok": True, "output": "applied"},
        "/api/setup/revert": {"ok": True, "output": "reverted"},
        "/api/cleanup/scan": SCAN,
        "/api/cleanup/run": {"ok": True, "output": "cleaned"},
        "/api/tooling/status": {"ok": True, "output": "", "tools": [{"tool": "git", "status": "Installed", "version": "2.47"}]},
        "/api/tooling/action": {"ok": True, "output": "", "tools": []},
    }

    def handle(route: Route) -> None:
        path = "/" + route.request.url.split("/", 3)[3]
        calls.append({
            "path": path,
            "method": route.request.method,
            "token": route.request.headers.get("x-sanewindows-token", ""),
            "body": route.request.post_data or "",
        })
        route.fulfill(status=200, content_type="application/json", body=json.dumps(answers[path]))

    for path in answers:
        page.route("**" + path, handle)


def open_app(browser: Browser, base_url: str, width: int = 1440, height: int = 900, scheme: str = "dark",
             preview: dict[str, object] | None = None) -> tuple[Page, list[dict[str, str]]]:
    """Open the app in a fresh context and wait for the settings to render."""
    context = browser.new_context(viewport={"width": width, "height": height}, color_scheme=scheme)
    page = context.new_page()
    calls: list[dict[str, str]] = []
    stub_api(page, calls, preview)
    page.goto(base_url)
    expect(page.locator(".setting-row").first).to_be_visible()
    return page, calls


def shot(page: Page, name: str) -> None:
    """Save a screenshot when SANE_WINDOWS_SHOT_DIR is set."""
    if SHOT_DIR:
        Path(SHOT_DIR).mkdir(parents=True, exist_ok=True)
        page.screenshot(path=str(Path(SHOT_DIR) / name))


def test_settings_render_with_descriptions_and_footer(browser: Browser, base_url: str) -> None:
    page, _ = open_app(browser, base_url)
    assert page.locator(".setting-row").count() >= 40
    assert page.locator(".setting-desc").count() >= 40
    expect(page.locator(".list-editor-title").first).to_contain_text("Bloatware List")
    expect(page.get_by_test_id("footer.info")).to_contain_text("Sane Windows")
    expect(page.get_by_test_id("footer.info")).to_contain_text("Workspace:")
    shot(page, "tweaks_1440_dark.png")
    page.context.close()


def test_search_filters_and_reports_no_match(browser: Browser, base_url: str) -> None:
    page, _ = open_app(browser, base_url)
    page.get_by_test_id("tweaks.search_input").fill("telemetry")
    assert 1 <= page.locator(".setting-row").count() <= 6
    page.get_by_test_id("tweaks.search_input").fill("zzzz-no-such-setting")
    expect(page.locator("#tweaksGrid")).to_contain_text("No settings match")
    page.context.close()


def test_preview_renders_plan_with_manual_badge_and_skips(browser: Browser, base_url: str) -> None:
    page, calls = open_app(browser, base_url)
    page.get_by_test_id("tweaks.preview_btn").click()
    expect(page.locator("#statusBanner")).to_contain_text("2 change(s) planned")
    rows = page.locator("#tweaksDiffHost tbody tr")
    assert rows.count() == 2
    expect(rows.nth(0)).to_contain_text("HideFileExt")
    expect(rows.nth(0).locator(".badge")).to_have_text("Revert")
    expect(rows.nth(1).locator(".badge")).to_have_text("Manual")
    expect(page.get_by_test_id("tweaks.skipped_note")).to_contain_text("privacy.disable_telemetry")
    assert all(len(call["token"]) == 64 for call in calls)
    shot(page, "plan_1440_dark.png")
    page.context.close()


def test_preview_failure_is_reported_as_failure(browser: Browser, base_url: str) -> None:
    page, _ = open_app(browser, base_url, preview={"ok": False, "output": "setup.ps1 not found in workspace."})
    page.get_by_test_id("tweaks.preview_btn").click()
    expect(page.locator("#statusBanner")).to_contain_text("Preview failed")
    expect(page.locator("#statusBanner")).to_have_class("status-banner is-error")
    expect(page.locator("#tweaksDiffCard")).to_be_hidden()
    expect(page.locator("#outputConsole")).to_contain_text("setup.ps1 not found")
    assert "failed" in page.locator("#statusBanner").inner_text().lower()
    page.context.close()


def test_apply_previews_first_and_lists_changes_in_the_dialog(browser: Browser, base_url: str) -> None:
    page, calls = open_app(browser, base_url)
    page.get_by_test_id("tweaks.apply_btn").click()
    expect(page.locator("#confirmMessage")).to_contain_text("Apply 2 change(s)")
    expect(page.locator("#confirmMessage")).to_contain_text("1 change(s) marked Manual")
    assert page.locator("#confirmDetails li").count() == 2
    assert not [call for call in calls if call["path"] == "/api/setup/apply"]
    shot(page, "apply_confirm_1440_dark.png")
    page.get_by_test_id("confirm.proceed_btn").click()
    expect(page.locator("#statusBanner")).to_contain_text("Changes applied")
    applied = [call for call in calls if call["path"] == "/api/setup/apply"]
    assert len(applied) == 1 and applied[0]["method"] == "POST"
    page.context.close()


def test_apply_with_empty_plan_never_calls_apply(browser: Browser, base_url: str) -> None:
    empty = {"ok": True, "output": "", "plan": {"isAdmin": True, "windowsBuild": 26100, "changes": [], "skipped": []}}
    page, calls = open_app(browser, base_url, preview=empty)
    page.get_by_test_id("tweaks.apply_btn").click()
    expect(page.locator("#statusBanner")).to_contain_text("Nothing to apply")
    expect(page.locator("#confirmOverlay")).to_be_hidden()
    assert not [call for call in calls if call["path"] == "/api/setup/apply"]
    page.context.close()


def test_clean_is_locked_until_a_scan_and_review_targets_start_unchecked(browser: Browser, base_url: str) -> None:
    page, calls = open_app(browser, base_url)
    page.get_by_test_id("tabs.cleanup").click()
    expect(page.get_by_test_id("cleanup.clean_btn")).to_be_disabled()
    expect(page.get_by_test_id("cleanup.select_all")).to_be_disabled()
    shot(page, "cleanup_empty_1440_dark.png")
    page.get_by_test_id("cleanup.scan_btn").click()
    expect(page.locator('[data-target-id="pip-cache"]')).to_be_checked()
    expect(page.locator('[data-target-id="docker-prune"]')).not_to_be_checked()
    expect(page.locator('[data-target-id="wsl-shutdown"]')).not_to_be_checked()
    assert page.locator(".badge-review").count() == 2
    expect(page.locator("#cleanupSelectionSummary")).to_contain_text("1 of 3 selected")
    shot(page, "cleanup_scanned_1440_dark.png")
    page.get_by_test_id("cleanup.clean_btn").click()
    expect(page.locator("#confirmMessage")).to_contain_text("Permanently clean 1 target(s)")
    assert page.locator("#confirmDetails li").all_inner_texts() == ["pip Download Cache"]
    page.get_by_test_id("confirm.proceed_btn").click()
    expect(page.locator("#statusBanner")).to_contain_text("Cleanup finished")
    run = [call for call in calls if call["path"] == "/api/cleanup/run"]
    assert json.loads(run[0]["body"])["targetIds"] == ["pip-cache"]
    expect(page.get_by_test_id("cleanup.clean_btn")).to_be_disabled()
    page.context.close()


def test_unselecting_everything_locks_clean_again(browser: Browser, base_url: str) -> None:
    page, _ = open_app(browser, base_url)
    page.get_by_test_id("tabs.cleanup").click()
    page.get_by_test_id("cleanup.scan_btn").click()
    page.locator('[data-target-id="pip-cache"]').uncheck()
    expect(page.get_by_test_id("cleanup.clean_btn")).to_be_disabled()
    page.get_by_test_id("cleanup.select_all").check()
    expect(page.locator("#cleanupSelectionSummary")).to_contain_text("3 of 3 selected")
    expect(page.get_by_test_id("cleanup.clean_btn")).to_be_enabled()
    assert page.get_by_test_id("cleanup.clean_btn").is_enabled()
    page.context.close()


def test_confirm_dialog_focus_escape_and_tab_trap(browser: Browser, base_url: str) -> None:
    page, calls = open_app(browser, base_url)
    page.get_by_test_id("tweaks.revert_btn").click()
    expect(page.locator("#statusBanner")).to_contain_text("No snapshot")
    page.get_by_test_id("tabs.tooling").click()
    page.get_by_test_id("tooling.update_btn").click()
    expect(page.get_by_test_id("confirm.cancel_btn")).to_be_focused()
    page.keyboard.press("Tab")
    expect(page.get_by_test_id("confirm.proceed_btn")).to_be_focused()
    page.keyboard.press("Tab")
    expect(page.get_by_test_id("confirm.cancel_btn")).to_be_focused()
    page.keyboard.press("Escape")
    expect(page.locator("#confirmOverlay")).to_be_hidden()
    expect(page.get_by_test_id("tooling.update_btn")).to_be_focused()
    assert not [call for call in calls if call["path"] == "/api/tooling/action"]
    page.context.close()


def test_tabs_expose_aria_state_and_arrow_keys(browser: Browser, base_url: str) -> None:
    page, _ = open_app(browser, base_url)
    tweaks = page.get_by_test_id("tabs.tweaks")
    cleanup = page.get_by_test_id("tabs.cleanup")
    expect(tweaks).to_have_attribute("aria-selected", "true")
    tweaks.focus()
    page.keyboard.press("ArrowRight")
    expect(cleanup).to_be_focused()
    expect(cleanup).to_have_attribute("aria-selected", "true")
    expect(tweaks).to_have_attribute("aria-selected", "false")
    expect(page.locator("#panelCleanup")).to_be_visible()
    page.keyboard.press("End")
    expect(page.get_by_test_id("tabs.tooling")).to_have_attribute("aria-selected", "true")
    assert page.get_by_test_id("tabs.tooling").get_attribute("aria-selected") == "true"
    page.context.close()


def test_theme_follows_os_then_persists_the_toggle(browser: Browser, base_url: str) -> None:
    page, _ = open_app(browser, base_url, scheme="light")
    expect(page.locator("html")).to_have_attribute("data-theme", "light")
    shot(page, "tweaks_1440_light.png")
    page.get_by_test_id("header.theme_toggle").click()
    assert page.locator("html").get_attribute("data-theme") is None
    page.wait_for_timeout(300)
    page.reload()
    expect(page.locator(".setting-row").first).to_be_visible()
    assert page.locator("html").get_attribute("data-theme") is None
    page.get_by_test_id("header.theme_toggle").click()
    page.wait_for_timeout(300)
    page.context.close()


@pytest.mark.parametrize(("width", "height"), [(1920, 1080), (1440, 900), (768, 1024), (360, 800)])
@pytest.mark.parametrize("scheme", ["dark", "light"])
def test_no_horizontal_overflow_and_touch_targets(browser: Browser, base_url: str, width: int, height: int, scheme: str) -> None:
    page, _ = open_app(browser, base_url, width=width, height=height, scheme=scheme)
    overflow = page.evaluate("document.documentElement.scrollWidth - document.documentElement.clientWidth")
    assert overflow <= 0
    small = page.evaluate(
        "Array.from(document.querySelectorAll('button, .setting-row label')).filter("
        "el => el.offsetParent !== null && el.getBoundingClientRect().height < 44).length"
    )
    assert small == 0
    shot(page, f"tweaks_{width}_{scheme}.png")
    page.context.close()


def test_no_console_errors_on_load(browser: Browser, base_url: str) -> None:
    context = browser.new_context(viewport={"width": 1440, "height": 900})
    page = context.new_page()
    errors: list[str] = []
    page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
    page.on("pageerror", lambda exc: errors.append(str(exc)))
    stub_api(page, [])
    page.goto(base_url)
    expect(page.locator(".setting-row").first).to_be_visible()
    assert errors == []
    context.close()


def test_list_editors_support_add_remove_and_defender_warning(browser: Browser, base_url: str) -> None:
    """List settings render with add/remove controls and a security warning for Defender."""
    page, _ = open_app(browser, base_url)
    def_editor = page.get_by_test_id("list.developer.defender_dev_exclusions")
    expect(def_editor).to_be_visible()
    warn_text = def_editor.locator(".list-warning").text_content() or ""
    assert "not scan files" in warn_text
    def_input = def_editor.locator(".list-add-input")
    def_input.fill("cargo.exe")
    def_editor.get_by_role("button", name="Add").click()
    expect(def_editor).to_contain_text("cargo.exe")
    assert "cargo.exe" in (def_editor.text_content() or "")
    def_editor.get_by_role("button", name="Remove cargo.exe").click()
    expect(def_editor).not_to_contain_text("cargo.exe")
    page.locator("details.more-options summary").click()
    export_btn = page.get_by_role("button", name="Export config.yaml")
    expect(export_btn).to_be_visible()
    export_btn.click()
    expect(page.locator("#statusBanner")).to_contain_text("Exported config.yaml profile.")
    page.context.close()


def test_live_tooling_status_is_native_fast_and_windows_only(base_url: str) -> None:
    """Verify native C# tooling diagnostics respond under 400ms and non-Windows artifacts are absent."""
    with urllib.request.urlopen(base_url, timeout=5) as home_resp:
        html = home_resp.read().decode("utf-8")
    assert "offline_engine.js" not in html
    assert not (REPO_DIR / "android").exists()
    assert not (REPO_DIR / "scripts" / "sane_windows_linux.py").exists()

    token_match = re.search(r'name="sw-token" content="([^"]+)"', html)
    assert token_match is not None
    tok = token_match.group(1)

    t0 = time.perf_counter()
    req = urllib.request.Request(
        f"{base_url}api/tooling/status",
        method="POST",
        headers={"Content-Type": "application/json", "X-SaneWindows-Token": tok},
        data=b"{}",
    )
    with urllib.request.urlopen(req, timeout=5) as resp:
        payload = json.loads(resp.read().decode("utf-8"))
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    assert payload["ok"] is True
    assert len(payload["tools"]) == 10
    assert elapsed_ms < 400.0
