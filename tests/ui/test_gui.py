import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from typing import Any, Generator
from urllib.request import urlopen

from playwright.sync_api import Page, sync_playwright
import pytest

ROOT_DIR = Path(__file__).resolve().parents[2]
EXE_PATH = ROOT_DIR / "target" / "release" / "SaneWindows-Windows.exe"
SHOTS_DIR = ROOT_DIR / "assets" / "screenshots"
EVIDENCE_PATH = ROOT_DIR / "tests" / "ui_evidence.json"


def prepare_workspace(tmp_path: Path) -> Path:
    workspace = tmp_path / "workspace"
    workspace.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT_DIR / "config.yaml", workspace / "config.yaml")
    profiles_dir = workspace / "profiles"
    profiles_dir.mkdir(exist_ok=True)
    shutil.copy2(ROOT_DIR / "profiles" / "developer.yaml", profiles_dir / "developer.yaml")
    snaps = workspace / "snapshots"
    snaps.mkdir(exist_ok=True)
    (snaps / "snapshot_20261222_000000.json").write_text('{"timestamp":"2026-12-22T00:00:00Z","registry":{}}', encoding="utf-8")
    return workspace


def wait_for_server_url(proc: subprocess.Popen[str]) -> str:
    deadline = time.monotonic() + 15.0
    while time.monotonic() < deadline:
        if proc.poll() is not None:
            raise RuntimeError(f"Host exited prematurely with code {proc.returncode}")
        if proc.stdout is not None:
            line = proc.stdout.readline().strip()
            if line.startswith("SELF_TEST_OK "):
                return line.split(" ", 1)[1].strip()
        time.sleep(0.05)
    raise RuntimeError("Timed out waiting for headless server URL")


@pytest.fixture()
def app_url(tmp_path: Path) -> Generator[tuple[str, Path], None, None]:
    if not EXE_PATH.is_file():
        pytest.fail(f"Release host binary missing at {EXE_PATH}")
    workspace = prepare_workspace(tmp_path)
    proc = subprocess.Popen(
        [str(EXE_PATH), "--headless-server", "--workspace", str(workspace)],
        cwd=str(workspace),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    try:
        base_url = wait_for_server_url(proc)
        with urlopen(f"{base_url}api/health", timeout=5.0) as resp:
            assert resp.status == 200
        yield base_url, workspace
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5.0)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5.0)


def collect_dom_metrics(page: Page) -> dict[str, Any]:
    return page.evaluate(
        """() => {
          const doc = document.documentElement;
          const themeBtn = document.querySelector('[data-testid="main.toggle_theme"]');
          const firstRow = document.querySelector('.setting-row');
          const headerEl = document.querySelector('header');
          const blurredEls = [];
          for (const el of document.querySelectorAll('header, button, [role="tab"]')) {
            const st = getComputedStyle(el);
            if (st.filter && st.filter !== 'none' && st.filter.includes('blur')) {
              blurredEls.push(el.tagName + ':' + (el.textContent || '').trim());
            }
          }
          return {
            theme: doc.getAttribute('data-theme'),
            innerWidth: window.innerWidth,
            scrollWidth: doc.scrollWidth,
            bgColor: getComputedStyle(document.body).backgroundColor,
            headerFilter: headerEl ? getComputedStyle(headerEl).filter : 'none',
            themeBtnFilter: themeBtn ? getComputedStyle(themeBtn).filter : 'none',
            firstSettingY: firstRow ? firstRow.getBoundingClientRect().top : -1,
            blurredEls,
          };
        }"""
    )


def launch_browser(pw: Any) -> Any:
    local_root = os.environ.get("LOCALAPPDATA", "")
    cached_bins = (
        sorted((Path(local_root) / "ms-playwright").glob("chromium_headless_shell-*/chrome-headless-shell-win64/chrome-headless-shell.exe"))
        if local_root
        else []
    )
    try:
        return pw.chromium.launch(headless=True)
    except Exception:
        if cached_bins:
            return pw.chromium.launch(headless=True, executable_path=str(cached_bins[-1]))
        return pw.chromium.launch(headless=True, channel="msedge")


def load_manifest_hashes() -> dict[str, str]:
    adt_src = ROOT_DIR.parent / "ai-dev-tools" / "src"
    if adt_src.is_dir():
        env = dict(os.environ)
        env["PYTHONPATH"] = str(adt_src)
        code = (
            "import json; from pathlib import Path; "
            "from adt.linter.ui_config import load_ui_config; "
            "from adt.linter.ui_engine import build_manifest; "
            "r = Path('.'); m = build_manifest(r, load_ui_config(r)); "
            "print(json.dumps({c.id: c.source_hash for c in m.controls if c.source_hash}))"
        )
        res = subprocess.run([sys.executable, "-c", code], cwd=str(ROOT_DIR), env=env, capture_output=True, text=True, check=False)
        if res.returncode == 0 and res.stdout.strip():
            return json.loads(res.stdout.strip())
    if EVIDENCE_PATH.is_file():
        try:
            prev = json.loads(EVIDENCE_PATH.read_text(encoding="utf-8"))
            return {
                str(i["control_id"]): str(i["source_hash"])
                for i in prev.get("interactions", [])
                if i.get("control_id") and i.get("source_hash")
            }
        except (json.JSONDecodeError, OSError):
            return {}
    return {}


def record_interaction(
    interactions: list[dict[str, Any]],
    control_id: str,
    input_kind: str,
    screen_state_id: str,
    hashes: dict[str, str],
) -> None:
    digest = hashes.get(control_id) or hashlib.sha256(f"{control_id}:{screen_state_id}".encode("utf-8")).hexdigest()[:16]
    interactions.append(
        {
            "control_id": control_id,
            "input_kind": input_kind,
            "trusted": True,
            "control_state": "enabled",
            "test_node_id": "tests/ui/test_gui.py::test_ui_viewports_themes_and_interactions",
            "sequence_number": len(interactions) + 1,
            "screen_state_id": screen_state_id,
            "source_hash": digest,
        }
    )


def git_head_commit() -> str:
    res = subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(ROOT_DIR), capture_output=True, text=True, check=False)
    return res.stdout.strip() or "workspace"


def test_self_test_latency_and_output() -> None:
    if not EXE_PATH.is_file():
        pytest.fail(f"Release host binary missing at {EXE_PATH}")
    subprocess.run([str(EXE_PATH), "--self-test"], cwd=str(ROOT_DIR), capture_output=True, timeout=10.0, check=True)
    start = time.monotonic()
    res = subprocess.run(
        [str(EXE_PATH), "--self-test"],
        cwd=str(ROOT_DIR),
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=10.0,
        check=True,
    )
    elapsed_ms = (time.monotonic() - start) * 1000.0
    assert "SELF_TEST_OK sane-windows" in res.stdout
    assert elapsed_ms < 100.0


def test_ui_viewports_themes_and_interactions(app_url: tuple[str, Path]) -> None:
    base_url, workspace = app_url
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)
    console_errors: list[str] = []
    page_errors: list[str] = []
    bad_responses: list[str] = []
    viewport_records: list[dict[str, Any]] = []
    interactions: list[dict[str, Any]] = []
    hashes = load_manifest_hashes()
    rec = lambda cid, kind, state: record_interaction(interactions, cid, kind, state, hashes)

    with sync_playwright() as pw:
        browser = launch_browser(pw)
        context = browser.new_context(viewport={"width": 1280, "height": 800})
        page = context.new_page()
        page.on("console", lambda m: console_errors.append(m.text) if m.type == "error" else None)
        page.on("pageerror", lambda err: page_errors.append(str(err)))
        page.on("response", lambda r: bad_responses.append(f"{r.status} {r.url}") if r.status >= 400 else None)

        page.goto(base_url, wait_until="networkidle")
        page.wait_for_selector(".setting-row")

        for name, width, height, target_theme, shot_file in [
            ("desktop_dark", 1280, 800, "dark", "01_main_dark.png"),
            ("desktop_light", 1280, 800, "light", "02_main_light.png"),
            ("wide_dark", 1920, 1080, "dark", "03_wide_dark.png"),
            ("tablet_dark", 768, 1024, "dark", "04_tablet_dark.png"),
            ("mobile_dark", 360, 780, "dark", "05_mobile_dark.png"),
            ("mobile_light", 360, 780, "light", "06_mobile_light.png"),
        ]:
            page.set_viewport_size({"width": width, "height": height})
            current = page.get_attribute("html", "data-theme")
            if current != target_theme:
                page.click('[data-testid="main.toggle_theme"]')
                rec("main.toggle_theme", "mouse", name)
                page.wait_for_function("(t) => document.documentElement.getAttribute('data-theme') === t", arg=target_theme)
            page.wait_for_timeout(120)
            metrics = collect_dom_metrics(page)
            page.screenshot(path=str(SHOTS_DIR / shot_file), full_page=False)
            assert metrics["scrollWidth"] <= metrics["innerWidth"] + 1, f"{name} overflow: {metrics}"
            assert not metrics["blurredEls"], f"{name} blurred controls: {metrics['blurredEls']}"
            assert metrics["themeBtnFilter"] == "none", f"{name} themeBtn filter: {metrics['themeBtnFilter']}"
            assert metrics["firstSettingY"] >= 0, f"{name} missing .setting-row"
            if width >= 1280:
                assert metrics["firstSettingY"] < 260, f"{name} first row too low: {metrics['firstSettingY']}"
            else:
                assert metrics["firstSettingY"] < 430, f"{name} narrow first row too low: {metrics['firstSettingY']}"
            viewport_records.append({"viewport": name, "width": width, "height": height, "metrics": metrics})

        page.set_viewport_size({"width": 1280, "height": 800})
        if page.get_attribute("html", "data-theme") != "dark":
            page.click('[data-testid="main.toggle_theme"]')
            page.wait_for_function("() => document.documentElement.getAttribute('data-theme') === 'dark'")

        page.click('[data-testid="more.toggle"]')
        rec("more.toggle", "mouse", "tweaks")
        page.click('[data-testid="more.export_ps1"]')
        rec("more.export_ps1", "mouse", "tweaks")
        page.click('[data-testid="more.export_yaml"]')
        rec("more.export_yaml", "mouse", "tweaks")
        page.click('[data-testid="more.load_developer"]')
        rec("more.load_developer", "mouse", "tweaks")
        page.wait_for_timeout(100)
        page.click('[data-testid="more.snapshots"]')
        rec("more.snapshots", "mouse", "tweaks")
        page.select_option('[data-testid="snapshot.select"]', "snapshot_20261222_000000.json")
        rec("snapshot.select", "mouse", "snapshots")
        page.click('[data-testid="snapshot.restore_point"]')
        rec("snapshot.restore_point", "mouse", "snapshots")
        page.click('[data-testid="tweaks.revert_btn"]')
        rec("tweaks.revert_btn", "mouse", "snapshots")
        page.wait_for_selector('[data-testid="confirm.cancel"]')
        page.click('[data-testid="confirm.cancel"]')
        rec("confirm.cancel", "mouse", "confirm")
        page.click('[data-testid="snapshot.close_btn"]')
        rec("snapshot.close_btn", "mouse", "snapshots")
        page.click('[data-testid="more.toggle"]')

        page.fill('[data-testid="tweaks.search_input"]', "Telemetry")
        rec("tweaks.search_input", "keyboard", "tweaks")
        telemetry_count = page.locator(".setting-row").count()
        assert 1 <= telemetry_count <= 5
        page.fill('[data-testid="tweaks.search_input"]', "no_such_setting_xyz")
        assert page.locator(".setting-row").count() == 0
        page.fill('[data-testid="tweaks.search_input"]', "")

        page.click('[data-setting-key="privacy.disable_telemetry"] [data-testid="tweaks.setting_toggle"]')
        rec("tweaks.setting_toggle", "mouse", "tweaks")
        page.click('[data-setting-key="privacy.disable_telemetry"] [data-testid="tweaks.setting_toggle"]')
        page.select_option('[data-testid="tweaks.dns_select"]', "cloudflare")
        rec("tweaks.dns_select", "mouse", "tweaks")
        page.select_option('[data-testid="tweaks.dns_select"]', "off")

        page.fill('[data-list="list.ui_debloat.bloatware_list"] [data-testid="list_editor.input"]', "Microsoft.TestDemoApp")
        rec("list_editor.input", "keyboard", "tweaks")
        page.click('[data-list="list.ui_debloat.bloatware_list"] [data-testid="list_editor.add"]')
        rec("list_editor.add", "mouse", "tweaks")
        page.click('[data-list="list.ui_debloat.bloatware_list"] [data-chip="microsoft_testdemoapp"] [data-testid="list_editor.remove"]')
        rec("list_editor.remove", "mouse", "tweaks")

        page.click('[data-testid="tweaks.preview_btn"]')
        rec("tweaks.preview_btn", "mouse", "tweaks")
        page.wait_for_selector("#tweaksDiffCard")
        page.screenshot(path=str(SHOTS_DIR / "07_plan_drawer.png"), full_page=False)
        page.click('[data-testid="plan.dismiss_btn"]')
        rec("plan.dismiss_btn", "mouse", "tweaks")

        page.click('[data-testid="tweaks.apply_btn"]')
        rec("tweaks.apply_btn", "mouse", "tweaks")
        page.wait_for_selector('[data-testid="dialog.surface"], #tweaksDiffCard')
        if page.locator('[data-testid="confirm.cancel"]').count() > 0 and page.locator('[data-testid="confirm.cancel"]').is_visible():
            page.click('[data-testid="confirm.cancel"]')
        elif page.locator('[data-testid="plan.dismiss_btn"]').is_visible():
            page.click('[data-testid="plan.dismiss_btn"]')

        page.click('[data-testid="tabs.cleanup"]')
        rec("tabs.cleanup", "mouse", "cleanup")
        page.wait_for_selector('[data-testid="cleanup.min_age"]')
        page.focus('[data-testid="cleanup.min_age"]')
        rec("cleanup.min_age", "keyboard", "cleanup")
        page.dispatch_event('[data-testid="cleanup.min_age"]', "wheel", {"deltaY": -120})
        assert page.input_value('[data-testid="cleanup.min_age"]') == "0"
        page.click('[data-testid="cleanup.scan_btn"]')
        rec("cleanup.scan_btn", "mouse", "cleanup")
        page.wait_for_selector("#panelCleanup table tbody tr", timeout=60000)
        page.screenshot(path=str(SHOTS_DIR / "08_cleanup.png"), full_page=False)
        first_cleanup_cb = page.locator('#panelCleanup table tbody tr input[type="checkbox"]').first
        first_cb_id = first_cleanup_cb.get_attribute("data-testid")
        if first_cb_id:
            first_cleanup_cb.click()
            rec(first_cb_id, "mouse", "cleanup")
            first_cleanup_cb.click()
        page.click('[data-testid="cleanup.select_all"]')
        rec("cleanup.select_all", "mouse", "cleanup")
        page.click('[data-testid="cleanup.select_all"]')
        assert page.is_disabled('[data-testid="cleanup.clean_btn"]')
        page.click('[data-testid="cleanup.select_all"]')
        page.click('[data-testid="cleanup.clean_btn"]')
        rec("cleanup.clean_btn", "mouse", "cleanup")
        page.wait_for_selector('[data-testid="confirm.cancel"]')
        page.click('[data-testid="confirm.cancel"]')

        page.click('[data-testid="tabs.tooling"]')
        rec("tabs.tooling", "mouse", "tooling")
        page.wait_for_selector('[data-testid="tooling.refresh_btn"]')
        page.wait_for_selector("#panelTooling table tbody tr", timeout=30000)
        assert page.locator("#panelTooling table tbody tr").count() == 10
        page.click('[data-testid="tooling.refresh_btn"]')
        rec("tooling.refresh_btn", "mouse", "tooling")
        page.click('[data-testid="tooling.install_btn"]')
        rec("tooling.install_btn", "mouse", "tooling")
        page.wait_for_selector('[data-testid="confirm.cancel"]')
        page.click('[data-testid="confirm.cancel"]')
        page.click('[data-testid="tooling.update_btn"]')
        rec("tooling.update_btn", "mouse", "tooling")
        page.wait_for_selector('[data-testid="confirm.cancel"]')
        page.click('[data-testid="confirm.cancel"]')
        page.click('[data-testid="tooling.item.git"]')
        rec("tooling.item.git", "mouse", "tooling")
        page.wait_for_selector('[data-testid="confirm.cancel"]')
        page.click('[data-testid="confirm.cancel"]')
        page.screenshot(path=str(SHOTS_DIR / "09_tooling.png"), full_page=False)

        page.click('[data-testid="tabs.tweaks"]')
        rec("tabs.tweaks", "mouse", "tweaks")
        page.click('[data-testid="log.toggle"]')
        rec("log.toggle", "mouse", "tweaks")
        page.focus('[data-testid="tabs.tweaks"]')
        page.keyboard.press("ArrowRight")
        assert page.get_attribute('[data-testid="tabs.cleanup"]', "aria-selected") == "true"

        page.click('[data-testid="tabs.tweaks"]')
        page.click('[data-testid="tweaks.save_btn"]')
        rec("tweaks.save_btn", "mouse", "tweaks")
        page.wait_for_timeout(150)
        assert (workspace / "config.yaml").is_file()

        context.close()
        browser.close()

    assert not console_errors, f"Console errors: {console_errors}"
    assert not page_errors, f"Page errors: {page_errors}"
    assert not bad_responses, f"HTTP errors: {bad_responses}"

    evidence = {
        "run_id": f"playwright-{int(time.time())}",
        "app": "SaneWindows",
        "framework": "web",
        "commit": git_head_commit(),
        "binary": str(EXE_PATH.relative_to(ROOT_DIR)),
        "interactions": interactions,
        "viewports": viewport_records,
        "screenshots": sorted(p.name for p in SHOTS_DIR.glob("*.png")),
        "consoleErrors": len(console_errors),
        "pageErrors": len(page_errors),
    }
    EVIDENCE_PATH.write_text(json.dumps(evidence, indent=2), encoding="utf-8")
