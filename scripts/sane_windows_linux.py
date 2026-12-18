"""Cross-platform companion host for Sane Windows on Linux desktop."""
from __future__ import annotations

import argparse
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import mimetypes
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from typing import Any
from urllib.parse import urlparse
import webbrowser

import yaml


def resolve_repo_root() -> Path:
    """Resolve PyInstaller bundle root or repository root directory."""
    if getattr(sys, "frozen", False) and hasattr(sys, "_MEIPASS"):
        return Path(getattr(sys, "_MEIPASS"))
    return Path(__file__).resolve().parent.parent


def parse_config_sections(config_path: Path) -> list[dict[str, Any]]:
    """Load config.yaml sections and preserve inline comment descriptions."""
    if not config_path.is_file():
        return []
    raw_lines = config_path.read_text(encoding="utf-8").splitlines()
    data = yaml.safe_load("\n".join(raw_lines)) or {}
    descriptions: dict[tuple[str, str], str] = {}
    current_section = ""
    pending_desc = ""
    for line in raw_lines:
        stripped = line.strip()
        if not stripped:
            pending_desc = ""
            continue
        if stripped.startswith("#"):
            body = stripped.lstrip("#").strip()
            if not re.fullmatch(r"[-=]{3,}", body):
                pending_desc = body
            continue
        if not line.startswith(" ") and stripped.endswith(":"):
            current_section = stripped[:-1]
            pending_desc = ""
            continue
        match = re.match(r"^([A-Za-z0-9_]+)\s*:", stripped)
        if current_section and match:
            descriptions[(current_section, match.group(1))] = pending_desc
            pending_desc = ""

    sections: list[dict[str, Any]] = []
    if isinstance(data, dict):
        for sec_name, sec_body in data.items():
            if not isinstance(sec_body, dict):
                continue
            items: list[dict[str, Any]] = []
            lists: list[dict[str, Any]] = []
            for key, value in sec_body.items():
                desc = descriptions.get((str(sec_name), str(key)), str(key).replace("_", " "))
                if isinstance(value, list):
                    lists.append({"key": str(key), "values": [str(v) for v in value], "description": desc})
                else:
                    items.append({"key": str(key), "enabled": bool(value), "description": desc})
            sections.append({"name": str(sec_name), "items": items, "lists": lists})
    return sections


def write_config_sections(config_path: Path, sections: list[dict[str, Any]]) -> None:
    """Serialize edited sections cleanly back into config.yaml."""
    payload: dict[str, dict[str, Any]] = {}
    for sec in sections:
        sec_name = str(sec.get("name", ""))
        if not sec_name:
            continue
        sec_map: dict[str, Any] = {}
        for item in sec.get("items", []):
            sec_map[str(item["key"])] = bool(item.get("enabled", False))
        for lst in sec.get("lists", []):
            sec_map[str(lst["key"])] = [str(v) for v in lst.get("values", [])]
        payload[sec_name] = sec_map
    config_path.write_text(yaml.safe_dump(payload, sort_keys=False), encoding="utf-8")


class CompanionServer(ThreadingHTTPServer):
    """HTTP server carrying workspace paths for companion requests."""

    def __init__(self, server_address: tuple[str, int], handler_cls: type[BaseHTTPRequestHandler], gui_dir: Path, root_dir: Path) -> None:
        self.gui_dir = gui_dir
        self.root_dir = root_dir
        self.theme = "dark"
        super().__init__(server_address, handler_cls)


class CompanionHandler(BaseHTTPRequestHandler):
    """Serve static frontend assets and local config.yaml profile APIs."""

    server: CompanionServer

    def log_message(self, format: str, *args: object) -> None:
        del format, args

    def _send_json(self, status: int, payload: dict[str, Any]) -> None:
        body = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def _send_file(self, path: Path, replace_token: bool = False) -> None:
        if not path.is_file():
            self._send_json(HTTPStatus.NOT_FOUND, {"ok": False, "output": "Asset not found"})
            return
        raw = path.read_bytes()
        if replace_token:
            raw = raw.decode("utf-8").replace("__SW_TOKEN__", "linux-companion").encode("utf-8")
        mime, _ = mimetypes.guess_type(str(path))
        if path.suffix.lower() == ".js":
            mime = "application/javascript"
        ctype = mime or "application/octet-stream"
        if ctype.startswith("text/") or ctype == "application/javascript":
            ctype = f"{ctype}; charset=utf-8"
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(raw)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self) -> None:
        """Serve frontend assets and read-only health/config/snapshot endpoints."""
        route = urlparse(self.path).path
        static_files = {
            "/": self.server.gui_dir / "index.html",
            "/index.html": self.server.gui_dir / "index.html",
            "/theme.css": self.server.gui_dir / "theme.css",
            "/styles.css": self.server.gui_dir / "styles.css",
            "/app.js": self.server.gui_dir / "app.js",
            "/offline_engine.js": self.server.gui_dir / "offline_engine.js",
            "/icon.png": self.server.root_dir / "assets" / "icon.png",
            "/config.yaml": self.server.root_dir / "config.yaml",
        }
        if route in static_files:
            self._send_file(static_files[route], replace_token=route in {"/", "/index.html"})
            return
        if route == "/api/health":
            self._send_json(
                HTTPStatus.OK,
                {
                    "ok": True,
                    "workspace": str(self.server.root_dir),
                    "workspaceDisplay": f"{self.server.root_dir} (Linux Profile Companion)",
                    "version": "linux-companion",
                    "isAdmin": True,
                    "embeddedWorkspace": False,
                    "theme": self.server.theme,
                },
            )
            return
        if route == "/api/config":
            sections = parse_config_sections(self.server.root_dir / "config.yaml")
            self._send_json(HTTPStatus.OK, {"ok": True, "sections": sections})
            return
        if route == "/api/snapshots":
            snaps_dir = self.server.root_dir / "snapshots"
            names = sorted(p.stem for p in snaps_dir.glob("*.json")) if snaps_dir.is_dir() else []
            self._send_json(HTTPStatus.OK, {"ok": True, "snapshots": names})
            return
        self._send_json(HTTPStatus.NOT_FOUND, {"ok": False, "output": f"Unknown route: {route}"})

    def do_POST(self) -> None:
        """Persist edited config.yaml, compute offline tweak plan, or inspect Linux CLIs."""
        route = urlparse(self.path).path
        raw_len = int(self.headers.get("Content-Length", "0") or "0")
        payload = json.loads(self.rfile.read(raw_len).decode("utf-8")) if raw_len > 0 else {}
        config_path = self.server.root_dir / "config.yaml"

        if route == "/api/prefs":
            if "theme" in payload:
                self.server.theme = str(payload["theme"])
            self._send_json(HTTPStatus.OK, {"ok": True})
            return
        if route == "/api/config":
            sections = payload.get("sections", [])
            if isinstance(sections, list) and config_path.parent.is_dir():
                write_config_sections(config_path, sections)
            self._send_json(HTTPStatus.OK, {"ok": True, "output": f"Saved {config_path.name}."})
            return
        if route == "/api/setup/preview":
            sections = parse_config_sections(config_path)
            changes: list[dict[str, Any]] = []
            for sec in sections:
                for item in sec.get("items", []):
                    if item.get("enabled"):
                        changes.append(
                            {
                                "category": sec["name"],
                                "setting": item["key"],
                                "description": item["description"],
                                "target": f"Windows {sec['name']}.{item['key']}",
                                "current": "Unapplied",
                                "desired": "Enabled",
                                "reversible": sec["name"] != "ui_debloat",
                            }
                        )
            self._send_json(
                HTTPStatus.OK,
                {
                    "ok": True,
                    "output": f"Planned {len(changes)} enabled setting(s) in {config_path.name}.",
                    "plan": {"isAdmin": False, "windowsBuild": 26100, "changes": changes, "skipped": []},
                },
            )
            return
        if route == "/api/tooling/status":
            rows = []
            for tool in ("git", "python", "uv", "npm", "cargo", "docker"):
                path_hit = shutil.which(tool)
                rows.append({"tool": tool, "status": "Installed" if path_hit else "Missing", "version": path_hit or "--"})
            self._send_json(HTTPStatus.OK, {"ok": True, "output": "Probed local PATH tooling.", "tools": rows})
            return
        self._send_json(HTTPStatus.OK, {"ok": True, "output": "Operation applies on a native Windows host."})


def start_companion_server(port: int = 0) -> tuple[CompanionServer, int]:
    """Start loopback HTTP server and return (server, bound_port)."""
    root_dir = resolve_repo_root()
    gui_dir = root_dir / "gui"
    srv = CompanionServer(("127.0.0.1", port), CompanionHandler, gui_dir, root_dir)
    return srv, int(srv.server_address[1])


def main(argv: list[str] | None = None) -> int:
    """Launch Sane Windows Linux Profile Companion or verify startup via --self-test."""
    parser = argparse.ArgumentParser(description="Sane Windows Linux Companion Studio.")
    parser.add_argument("--self-test", action="store_true", help="Verify server startup and exit cleanly.")
    parser.add_argument("--port", type=int, default=0, help="Loopback HTTP port.")
    args = parser.parse_args(argv)

    server, port = start_companion_server(args.port)
    if args.self_test:
        server.server_close()
        sys.stdout.write(f"SELF_TEST_OK http://127.0.0.1:{port}/\n")
        return 0

    url = f"http://127.0.0.1:{port}/"
    for candidate in ("google-chrome", "chromium", "chromium-browser"):
        exe = shutil.which(candidate)
        if exe:
            subprocess.Popen([exe, f"--app={url}", "--new-window"], start_new_session=True)
            break
    else:
        if os.environ.get("DISPLAY") or os.environ.get("WAYLAND_DISPLAY"):
            webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        sys.stdout.write("Companion server stopped.\n")
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
