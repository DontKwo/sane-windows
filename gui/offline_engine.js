(function () {
  "use strict";

  const DEFAULT_SECTIONS = [
    {
      name: "privacy",
      items: [
        { key: "disable_telemetry", type: "bool", value: true, description: "Restricts diagnostic data collection to the minimum security level" },
        { key: "disable_advertising_id", type: "bool", value: true, description: "Disables advertising ID, tracking across apps, and tailored experiences" },
        { key: "disable_bing_search", type: "bool", value: true, description: "Disables Bing/web search results inside Start Menu search" },
        { key: "disable_activity_history", type: "bool", value: true, description: "Stops collecting and uploading Timeline activity history" },
        { key: "disable_feedback_prompts", type: "bool", value: true, description: "Disables Windows feedback popups" },
        { key: "disable_telemetry_tasks", type: "bool", value: false, description: "Disables six telemetry and customer experience scheduled tasks" },
        { key: "disable_suggested_actions", type: "bool", value: true, description: "Disables Suggested Actions clipboard tracking" },
        { key: "disable_diagtrack_service", type: "bool", value: false, description: "Disables DiagTrack telemetry service" }
      ]
    },
    {
      name: "explorer",
      items: [
        { key: "show_file_extensions", type: "bool", value: true, description: "Show file extensions in File Explorer" },
        { key: "show_hidden_files", type: "bool", value: false, description: "Show hidden files, folders, and drives" },
        { key: "launch_to_this_pc", type: "bool", value: false, description: "Open File Explorer directly to This PC" },
        { key: "show_full_path_in_title", type: "bool", value: true, description: "Display full path in Explorer title bars" },
        { key: "enable_taskbar_end_task", type: "bool", value: true, description: "Enable End Task on taskbar context menu" },
        { key: "disable_search_highlights", type: "bool", value: true, description: "Disable search highlights in taskbar search" },
        { key: "disable_store_app_prompt", type: "bool", value: true, description: "Prevent Microsoft Store lookup prompts for unknown files" },
        { key: "disable_lock_screen_ads", type: "bool", value: true, description: "Disable rotating spotlight tips on lock screen" }
      ]
    },
    {
      name: "performance",
      items: [
        { key: "disable_startup_delay", type: "bool", value: true, description: "Remove artificial startup delay for desktop apps" },
        { key: "disable_edge_background_tasks", type: "bool", value: true, description: "Stop Microsoft Edge pre-launching in background" },
        { key: "disable_fast_startup", type: "bool", value: false, description: "Disable hibernation Fast Startup kernel state" },
        { key: "unlock_ultimate_performance", type: "bool", value: false, description: "Unlock Windows Ultimate Performance power scheme" },
        { key: "enable_hardware_gpu_scheduling", type: "bool", value: true, description: "Enable Hardware Accelerated GPU Scheduling" }
      ]
    },
    {
      name: "ui_debloat",
      items: [
        { key: "bloatware_list", type: "list", value: ["Clipchamp.Clipchamp", "Microsoft.BingNews", "Microsoft.BingWeather", "Microsoft.GamingApp", "Microsoft.People"], description: "Appx packages removed when promotional cleanup runs" },
        { key: "remove_bloatware_apps", type: "bool", value: false, description: "Remove listed promotional Microsoft Store packages" }
      ]
    },
    {
      name: "developer",
      items: [
        { key: "defender_dev_exclusions", type: "list", value: ["node.exe", "python.exe", "git.exe", "rustc.exe"], description: "Executables or folders excluded from Windows Defender scan" },
        { key: "enable_long_paths", type: "bool", value: true, description: "Allow Win32 paths longer than 260 characters" }
      ]
    }
  ];

  let sectionsState = JSON.parse(JSON.stringify(DEFAULT_SECTIONS));
  let yamlLoaded = false;

  function isStaticDeployment() {
    const host = String(window.location.hostname || "");
    const proto = String(window.location.protocol || "");
    return host === "dontkwo.github.io" || host === "appassets.androidplatform.net" || proto === "file:";
  }

  function parseYamlSections(yamlText) {
    const lines = yamlText.split(/\r?\n/);
    const parsed = [];
    let currentSection = null;
    let currentList = null;
    let pendingDesc = "";

    for (let idx = 0; idx < lines.length; idx++) {
      const line = lines[idx];
      const trimmed = line.trim();
      if (!trimmed) {
        pendingDesc = "";
        continue;
      }
      if (trimmed.startsWith("#")) {
        const body = trimmed.replace(/^#+\s*/, "");
        if (!/^[-=]{3,}/.test(body)) pendingDesc = body;
        continue;
      }
      if (!line.startsWith(" ") && trimmed.endsWith(":")) {
        currentSection = { name: trimmed.slice(0, -1), items: [] };
        parsed.push(currentSection);
        currentList = null;
        pendingDesc = "";
        continue;
      }
      if (currentSection && currentList && /^\s*-\s+/.test(line)) {
        const entryText = trimmed.replace(/^-\s+/, "").replace(/^["']|["']$/g, "");
        currentList.value.push(entryText);
        continue;
      }
      const match = trimmed.match(/^([A-Za-z0-9_]+)\s*:\s*(.*)$/);
      if (currentSection && match) {
        const key = match[1];
        const raw = match[2].trim();
        if (raw === "" || raw === "[]") {
          currentList = { key: key, type: "list", value: [], description: pendingDesc || key.replace(/_/g, " ") };
          currentSection.items.push(currentList);
        } else {
          currentList = null;
          const boolVal = raw === "true";
          currentSection.items.push({ key: key, type: "bool", value: boolVal, description: pendingDesc || key.replace(/_/g, " ") });
        }
        pendingDesc = "";
      }
    }
    return parsed.length > 0 ? parsed : DEFAULT_SECTIONS;
  }

  function setPending(isLoading) {
    if (document && document.body) {
      document.body.dataset.pending = isLoading ? "true" : "false";
    }
  }

  async function ensureConfigLoaded() {
    if (yamlLoaded) return;
    yamlLoaded = true;
    setPending(true);
    try {
      const resp = await fetch("./config.yaml", { cache: "no-store" });
      if (resp.ok) {
        const yamlText = await resp.text();
        sectionsState = parseYamlSections(yamlText);
      }
    } catch (err) {
      sectionsState = JSON.parse(JSON.stringify(DEFAULT_SECTIONS));
    } finally {
      setPending(false);
    }
  }

  function exportYaml(sections) {
    const out = ["# Sane Windows configuration exported from cross-platform profile studio", ""];
    (sections || sectionsState).forEach(function (sec) {
      out.push(sec.name + ":");
      (sec.items || []).forEach(function (item) {
        if (item.description) out.push("  # " + item.description);
        if (item.type === "list") {
          const vals = Array.isArray(item.value) ? item.value : [];
          if (vals.length === 0) {
            out.push("  " + item.key + ": []");
          } else {
            out.push("  " + item.key + ":");
            vals.forEach(function (entry) { out.push("    - " + JSON.stringify(String(entry))); });
          }
        } else {
          out.push("  " + item.key + ": " + (item.value ? "true" : "false"));
        }
      });
      out.push("");
    });
    return out.join("\n");
  }

  function computeOfflinePlan() {
    const changes = [];
    sectionsState.forEach(function (sec) {
      (sec.items || []).forEach(function (item) {
        if (item.type === "bool" && item.value) {
          changes.push({
            category: sec.name,
            setting: item.key,
            description: item.description || item.key,
            target: "HKLM / HKCU (" + sec.name + "." + item.key + ")",
            current: "Default",
            desired: "Enabled",
            reversible: sec.name !== "ui_debloat"
          });
        }
      });
    });
    return { isAdmin: false, windowsBuild: 26100, changes: changes, skipped: [] };
  }

  async function handleGet(url) {
    await ensureConfigLoaded();
    if (url === "/api/health") {
      return {
        ok: true,
        workspace: "offline-companion",
        workspaceDisplay: "Browser Profile Studio (export config.yaml for Windows setup.ps1)",
        version: "companion",
        isAdmin: false,
        embeddedWorkspace: false,
        theme: window.localStorage.getItem("sanewindows.theme") || ""
      };
    }
    if (url === "/api/config") {
      return { ok: true, sections: sectionsState };
    }
    if (url === "/api/snapshots") {
      return { ok: true, snapshots: ["offline-sample-snapshot"] };
    }
    return { ok: true };
  }

  async function handlePost(url, payload) {
    await ensureConfigLoaded();
    if (url === "/api/prefs") {
      if (payload && payload.theme) window.localStorage.setItem("sanewindows.theme", String(payload.theme));
      return { ok: true };
    }
    if (url === "/api/config") {
      if (payload && Array.isArray(payload.sections)) sectionsState = payload.sections;
      return { ok: true, output: "Saved profile in browser session. Use More options -> Export config.yaml." };
    }
    if (url === "/api/setup/preview") {
      const plan = computeOfflinePlan();
      return {
        ok: true,
        output: "Offline companion preview calculated " + plan.changes.length + " enabled tweak(s).",
        plan: plan
      };
    }
    if (url === "/api/setup/apply") {
      return { ok: true, output: "Browser preview only: export config.yaml and run setup.ps1 on Windows to apply tweaks." };
    }
    if (url === "/api/setup/revert") {
      return { ok: true, output: "Windows snapshot revert runs locally via SaneWindows-Windows.exe or setup.ps1 -Revert." };
    }
    if (url === "/api/cleanup/scan") {
      return {
        ok: true,
        totalSize: "1.85 GB (estimated)",
        output: "Offline cleanup target inventory ready.",
        items: [
          { id: "pip-cache", name: "pip Download Cache", category: "Package cache", sizeBytes: 1200000000, sizeLabel: "1.12 GB", effect: "Packages download again on demand.", risk: "low", isCommand: false, selected: true },
          { id: "uv-cache", name: "uv Python Cache", category: "Package cache", sizeBytes: 780000000, sizeLabel: "744 MB", effect: "Rebuilds environment wheels on demand.", risk: "low", isCommand: false, selected: true },
          { id: "docker-prune", name: "Docker System Prune", category: "Containers", sizeBytes: 0, sizeLabel: "Review on Windows", effect: "Deletes stopped containers.", risk: "review", isCommand: true, selected: false }
        ]
      };
    }
    if (url === "/api/cleanup/run") {
      return { ok: true, output: "Cleanup execution requires the native Windows host app." };
    }
    if (url === "/api/tooling/status") {
      return {
        ok: true,
        output: "Companion CLI matrix (run on Windows host to probe live local versions).",
        tools: [
          { tool: "git", status: "Companion profile", version: "check on host" },
          { tool: "uv", status: "Companion profile", version: "check on host" },
          { tool: "python", status: "Companion profile", version: "check on host" }
        ]
      };
    }
    return { ok: true, output: "Completed in offline companion mode." };
  }

  window.SaneWindowsOffline = {
    isStaticDeployment: isStaticDeployment,
    handleGet: handleGet,
    handlePost: handlePost,
    exportYaml: exportYaml
  };
})();
