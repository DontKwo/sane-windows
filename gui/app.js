(function () {
  "use strict";

  const state = {
    sections: [],
    cleanupItems: [],
    toolingLoaded: false,
    pendingAction: null,
    confirmOpener: null,
    filter: "",
    busy: false,
    lastTrigger: null,
    health: null
  };

  const actionIds = [
    "tweaks.save_btn", "tweaks.preview_btn", "tweaks.apply_btn", "tweaks.revert_btn",
    "cleanup.scan_btn", "cleanup.clean_btn",
    "tooling.refresh_btn", "tooling.install_btn", "tooling.update_btn"
  ];

  const tokenMeta = document.querySelector('meta[name="sw-token"]');
  const apiToken = tokenMeta ? tokenMeta.getAttribute("content") : "";

  function byTestId(id) {
    return document.querySelector('[data-testid="' + id + '"]');
  }

  function setStatus(text, isError) {
    const banner = document.getElementById("statusBanner");
    if (!banner) return;
    banner.textContent = text;
    banner.classList.toggle("is-error", Boolean(isError));
  }

  function appendLog(text) {
    const box = document.getElementById("outputConsole");
    if (box) box.textContent = text || "Completed.";
  }

  function reportFailure(statusText, err) {
    setStatus(statusText, true);
    appendLog(String(err && err.message ? err.message : err));
  }

  window.addEventListener("error", function (event) {
    reportFailure("An unexpected UI error occurred. See the Execution Log.", event.message || "Unknown error");
  });

  window.addEventListener("unhandledrejection", function (event) {
    reportFailure("The operation did not complete. See the Execution Log.", event.reason || "Unknown rejection");
  });

  let pendingCount = 0;

  function setPending(delta) {
    pendingCount = Math.max(0, pendingCount + delta);
    document.body.dataset.pending = pendingCount > 0 ? "true" : "false";
  }

  function pulseConfirm(testId) {
    const btn = byTestId(testId);
    if (!btn) return;
    btn.classList.remove("ui-pulse-confirm");
    void btn.offsetWidth;
    btn.classList.add("ui-pulse-confirm");
  }

  async function apiGet(url) {
    setPending(1);
    try {
      const resp = await fetch(url, { cache: "no-store", headers: { "X-SaneWindows-Token": apiToken } });
      if (!resp.ok) throw new Error("Request to " + url + " failed with status " + resp.status);
      return await resp.json();
    } finally {
      setPending(-1);
    }
  }

  async function apiPost(url, payload) {
    setPending(1);
    try {
      const resp = await fetch(url, {
        method: "POST",
        headers: { "Content-Type": "application/json", "X-SaneWindows-Token": apiToken },
        body: JSON.stringify(payload || {})
      });
      if (!resp.ok) throw new Error("Request to " + url + " failed with status " + resp.status);
      return await resp.json();
    } finally {
      setPending(-1);
    }
  }

  function setBusy(isBusy) {
    if (isBusy) state.lastTrigger = document.activeElement;
    state.busy = isBusy;
    actionIds.forEach(function (id) {
      const btn = byTestId(id);
      if (btn) btn.disabled = isBusy || btn.dataset.locked === "true";
    });
    document.querySelectorAll('button[data-action="tool"]').forEach(function (btn) {
      btn.disabled = isBusy;
    });
  }

  async function runAction(failText, fn) {
    if (state.busy) return;
    setBusy(true);
    try {
      await fn();
    } catch (err) {
      reportFailure(failText, err);
    } finally {
      setBusy(false);
    }
  }

  function formatLabel(key) {
    return key.replace(/_/g, " ").replace(/\b\w/g, function (ch) { return ch.toUpperCase(); });
  }

  function formatBytes(bytes) {
    const num = Number(bytes || 0);
    if (num >= 1073741824) return (num / 1073741824).toFixed(2) + " GB";
    if (num >= 1048576) return (num / 1048576).toFixed(2) + " MB";
    if (num >= 1024) return (num / 1024).toFixed(2) + " KB";
    return num + " B";
  }

  function addCell(tr, text, className) {
    const td = document.createElement("td");
    td.textContent = text;
    if (className) td.className = className;
    tr.appendChild(td);
    return td;
  }

  function addMutedParagraph(host, text) {
    const p = document.createElement("p");
    p.className = "muted";
    p.textContent = text;
    host.appendChild(p);
  }

  function buildTable(headers) {
    const table = document.createElement("table");
    const thead = document.createElement("thead");
    const headRow = document.createElement("tr");
    headers.forEach(function (title) {
      const th = document.createElement("th");
      th.scope = "col";
      th.textContent = title;
      headRow.appendChild(th);
    });
    thead.appendChild(headRow);
    table.appendChild(thead);
    table.appendChild(document.createElement("tbody"));
    return table;
  }

  function renderTweaks() {
    const host = document.getElementById("tweaksGrid");
    if (!host) return;
    host.textContent = "";
    const term = state.filter.trim().toLowerCase();

    if (state.sections.length === 0) {
      addMutedParagraph(host, "No settings found. config.yaml is missing or empty in the workspace folder shown at the bottom of this window.");
      return;
    }

    let shown = 0;
    state.sections.forEach(function (sec) {
      const visibleItems = (sec.items || []).filter(function (item) {
        const haystack = (item.key + " " + sec.name + " " + (item.description || "")).toLowerCase();
        return !term || haystack.includes(term);
      });
      const visibleLists = (sec.lists || []).filter(function (lst) {
        const vals = (lst.values || []).join(" ");
        const haystack = (lst.key + " " + sec.name + " " + (lst.description || "") + " " + vals).toLowerCase();
        return !term || haystack.includes(term);
      });
      if (visibleItems.length === 0 && visibleLists.length === 0) return;
      shown += visibleItems.length + visibleLists.length;

      const card = document.createElement("div");
      card.className = "panel-surface";
      const heading = document.createElement("h2");
      heading.textContent = formatLabel(sec.name);
      card.appendChild(heading);

      visibleItems.forEach(function (item) {
        const row = document.createElement("div");
        row.className = "setting-row";
        const label = document.createElement("label");

        const checkbox = document.createElement("input");
        checkbox.type = "checkbox";
        checkbox.checked = Boolean(item.enabled);
        checkbox.dataset.settingKey = sec.name + "." + item.key;
        checkbox.addEventListener("change", function () {
          item.enabled = checkbox.checked;
        });

        const textWrap = document.createElement("span");
        textWrap.className = "setting-text";
        const nameSpan = document.createElement("span");
        nameSpan.textContent = formatLabel(item.key);
        textWrap.appendChild(nameSpan);
        if (item.description) {
          const descSpan = document.createElement("span");
          descSpan.className = "setting-desc";
          descSpan.textContent = item.description;
          textWrap.appendChild(descSpan);
        }

        label.appendChild(checkbox);
        label.appendChild(textWrap);
        row.appendChild(label);
        card.appendChild(row);
      });

      visibleLists.forEach(function (list) {
        card.appendChild(buildListEditor(sec.name, list));
      });

      host.appendChild(card);
    });

    if (shown === 0) {
      addMutedParagraph(host, "No settings match \"" + state.filter + "\".");
    }
  }

  function buildListEditor(sectionName, list) {
    if (!Array.isArray(list.values)) list.values = [];
    const wrap = document.createElement("div");
    wrap.className = "list-editor";
    wrap.dataset.testid = "list." + sectionName + "." + list.key;

    const title = document.createElement("div");
    title.className = "list-editor-title";
    title.textContent = formatLabel(list.key);
    wrap.appendChild(title);

    if (list.key === "defender_dev_exclusions") {
      const warn = document.createElement("div");
      warn.className = "notice notice-warn list-warning";
      warn.setAttribute("role", "note");
      warn.textContent = "Security warning: Windows Defender does not scan files opened by excluded processes. Only add trusted developer executables.";
      wrap.appendChild(warn);
    } else if (list.description) {
      const desc = document.createElement("div");
      desc.className = "setting-desc";
      desc.textContent = list.description;
      wrap.appendChild(desc);
    }

    const itemsBox = document.createElement("div");
    itemsBox.className = "list-items";
    if (list.values.length === 0) {
      addMutedParagraph(itemsBox, "No entries configured.");
    } else {
      list.values.forEach(function (val, idx) {
        const chip = document.createElement("div");
        chip.className = "list-chip";
        const span = document.createElement("span");
        span.textContent = val;
        const rmBtn = document.createElement("button");
        rmBtn.type = "button";
        rmBtn.className = "btn-secondary list-remove-btn";
        rmBtn.textContent = "Remove";
        rmBtn.setAttribute("aria-label", "Remove " + val);
        rmBtn.addEventListener("click", function () {
          list.values.splice(idx, 1);
          renderTweaks();
        });
        chip.appendChild(span);
        chip.appendChild(rmBtn);
        itemsBox.appendChild(chip);
      });
    }
    wrap.appendChild(itemsBox);

    const addRow = document.createElement("div");
    addRow.className = "list-add-row";
    const input = document.createElement("input");
    input.type = "text";
    input.className = "search-input list-add-input";
    input.placeholder = list.key === "defender_dev_exclusions" ? "e.g. node.exe" : "Add package id...";
    input.setAttribute("aria-label", "Add entry to " + formatLabel(list.key));
    const addBtn = document.createElement("button");
    addBtn.type = "button";
    addBtn.className = "btn-secondary";
    addBtn.textContent = "Add";
    function submitNewEntry() {
      const nextVal = input.value.trim();
      if (!nextVal) return;
      if (!list.values.some(function (existing) { return existing.toLowerCase() === nextVal.toLowerCase(); })) {
        list.values.push(nextVal);
      }
      input.value = "";
      renderTweaks();
    }
    addBtn.addEventListener("click", submitNewEntry);
    input.addEventListener("keydown", function (ev) {
      if (ev.key === "Enter") {
        ev.preventDefault();
        submitNewEntry();
      }
    });
    addRow.appendChild(input);
    addRow.appendChild(addBtn);
    wrap.appendChild(addRow);

    return wrap;
  }

  function renderPlan(plan) {
    const card = document.getElementById("tweaksDiffCard");
    const host = document.getElementById("tweaksDiffHost");
    if (!card || !host) return;
    host.textContent = "";
    card.hidden = false;

    const changes = (plan && plan.changes) || [];
    const skipped = (plan && plan.skipped) || [];

    if (changes.length === 0) {
      addMutedParagraph(host, "Nothing to change. Every checked setting already matches this PC.");
    } else {
      const table = buildTable(["Setting", "Target", "Current", "New", "Undo"]);
      const tbody = table.querySelector("tbody");
      changes.forEach(function (row) {
        const tr = document.createElement("tr");
        addCell(tr, row.description || formatLabel(String(row.setting || "")));
        addCell(tr, String(row.target || ""), "target-cell");
        addCell(tr, String(row.current || ""));
        addCell(tr, String(row.desired || ""));
        const undoTd = document.createElement("td");
        const badge = document.createElement("span");
        badge.className = "badge " + (row.reversible ? "badge-ok" : "badge-review");
        badge.textContent = row.reversible ? "Revert" : "Manual";
        undoTd.appendChild(badge);
        tr.appendChild(undoTd);
        tbody.appendChild(tr);
      });
      host.appendChild(table);
    }

    if (skipped.length > 0) {
      const note = document.createElement("p");
      note.className = "list-note";
      note.dataset.testid = "tweaks.skipped_note";
      note.textContent = skipped.length + " checked setting(s) skipped: " +
        skipped.map(function (it) { return it.setting + " (" + it.reason + ")"; }).join("; ");
      host.appendChild(note);
    }
  }

  function renderSnapshots(snapshots) {
    const select = document.getElementById("tweaks.snapshot_select");
    if (!select) return;
    select.textContent = "";
    if (!snapshots || snapshots.length === 0) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = "No snapshots saved yet";
      select.appendChild(opt);
      return;
    }
    snapshots.forEach(function (name) {
      const opt = document.createElement("option");
      opt.value = name;
      opt.textContent = name;
      select.appendChild(opt);
    });
  }

  function updateCleanupSummary() {
    const summaryEl = document.getElementById("cleanupSelectionSummary");
    const selectAllEl = document.getElementById("cleanup.select_all");
    const cleanBtn = byTestId("cleanup.clean_btn");
    const selected = state.cleanupItems.filter(function (it) { return it.selected; });
    const totalBytes = selected.reduce(function (acc, it) { return acc + Number(it.sizeBytes || 0); }, 0);
    if (summaryEl) {
      summaryEl.textContent = selected.length + " of " + state.cleanupItems.length + " selected (" + formatBytes(totalBytes) + " measured)";
    }
    if (selectAllEl) {
      selectAllEl.disabled = state.cleanupItems.length === 0;
      selectAllEl.checked = state.cleanupItems.length > 0 && selected.length === state.cleanupItems.length;
    }
    if (cleanBtn) {
      cleanBtn.dataset.locked = selected.length === 0 ? "true" : "false";
      cleanBtn.disabled = state.busy || selected.length === 0;
    }
  }

  function renderCleanupTable(items) {
    state.cleanupItems = (items || []).map(function (item) {
      return Object.assign({}, item, { selected: Boolean(item.selected) });
    });
    const host = document.getElementById("cleanupTableHost");
    if (!host) return;
    host.textContent = "";
    if (state.cleanupItems.length === 0) {
      addMutedParagraph(host, "Nothing to clean for the selected age filter.");
      updateCleanupSummary();
      return;
    }
    const table = buildTable(["Clean", "Target", "Category", "Reclaimable", "What it does"]);
    const tbody = table.querySelector("tbody");
    state.cleanupItems.forEach(function (rowItem) {
      const tr = document.createElement("tr");
      const checkTd = document.createElement("td");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.className = "cleanup-row-check";
      box.checked = rowItem.selected;
      box.dataset.targetId = rowItem.id;
      box.setAttribute("aria-label", "Select " + (rowItem.name || rowItem.id));
      box.addEventListener("change", function () {
        rowItem.selected = box.checked;
        updateCleanupSummary();
      });
      checkTd.appendChild(box);
      tr.appendChild(checkTd);

      addCell(tr, rowItem.name || rowItem.id);
      addCell(tr, rowItem.category || "Cache");
      addCell(tr, rowItem.sizeLabel || "0 B");

      const noteTd = document.createElement("td");
      if (rowItem.risk !== "low") {
        const badge = document.createElement("span");
        badge.className = "badge badge-review";
        badge.textContent = "Review";
        noteTd.appendChild(badge);
        noteTd.appendChild(document.createTextNode(" "));
      }
      noteTd.appendChild(document.createTextNode(rowItem.effect || ""));
      tr.appendChild(noteTd);
      tbody.appendChild(tr);
    });
    host.appendChild(table);
    updateCleanupSummary();
  }

  function renderToolingTable(rows) {
    const host = document.getElementById("toolingTableHost");
    if (!host) return;
    host.textContent = "";
    if (!rows || rows.length === 0) {
      addMutedParagraph(host, "Click Refresh Diagnostics to inspect installed developer CLIs.");
      return;
    }
    const table = buildTable(["Tool", "Status", "Version", "Action"]);
    const tbody = table.querySelector("tbody");
    rows.forEach(function (item) {
      const tr = document.createElement("tr");
      addCell(tr, item.tool || "");
      const stTd = document.createElement("td");
      const badge = document.createElement("span");
      const isInstalled = String(item.status || "").toLowerCase() === "installed";
      badge.className = "badge " + (isInstalled ? "badge-ok" : "badge-warn");
      badge.textContent = item.status || "Unknown";
      stTd.appendChild(badge);
      tr.appendChild(stTd);
      addCell(tr, item.version || "");

      const actTd = document.createElement("td");
      const btn = document.createElement("button");
      btn.type = "button";
      btn.dataset.action = "tool";
      btn.className = isInstalled ? "btn-secondary" : "btn-primary";
      const mode = isInstalled ? "update" : "install";
      btn.textContent = isInstalled ? "Update" : "Install";
      btn.addEventListener("click", function () {
        openConfirm((isInstalled ? "Update " : "Install ") + item.tool + " with winget, scoop or choco? This downloads and runs an installer.", [], function () {
          return runToolingAction(mode, item.tool);
        });
      });
      actTd.appendChild(btn);
      tr.appendChild(actTd);
      tbody.appendChild(tr);
    });
    host.appendChild(table);
  }

  async function runToolingAction(mode, toolName) {
    const label = (mode === "install" ? "Installing " : "Updating ") + (toolName || "developer tools");
    setStatus(label + "...");
    const payload = toolName ? { mode: mode, tool: toolName } : { mode: mode };
    const res = await apiPost("/api/tooling/action", payload);
    renderToolingTable(res.tools || []);
    setStatus(res.ok ? "Tooling action finished." : "Tooling action failed. See the Execution Log.", !res.ok);
    appendLog(res.output || "");
  }

  async function refreshToolingDiagnostics() {
    setStatus("Inspecting installed developer CLIs...");
    const res = await apiPost("/api/tooling/status", {});
    state.toolingLoaded = true;
    renderToolingTable(res.tools || []);
    setStatus(res.ok ? "Tooling check complete." : "Tooling check failed. See the Execution Log.", !res.ok);
    appendLog(res.output || "");
  }

  const tabMap = {
    "tabs.tweaks": "panelTweaks",
    "tabs.cleanup": "panelCleanup",
    "tabs.tooling": "panelTooling"
  };

  function switchTab(activeId, moveFocus) {
    Object.keys(tabMap).forEach(function (tabId) {
      const btn = byTestId(tabId);
      const panel = document.getElementById(tabMap[tabId]);
      const isSelected = tabId === activeId;
      if (btn) {
        btn.classList.toggle("active", isSelected);
        btn.setAttribute("aria-selected", isSelected ? "true" : "false");
        btn.tabIndex = isSelected ? 0 : -1;
        if (isSelected && moveFocus) btn.focus();
      }
      if (panel) panel.hidden = !isSelected;
    });
    if (activeId === "tabs.tooling" && !state.toolingLoaded) {
      runAction("Unable to inspect developer CLIs.", refreshToolingDiagnostics);
    }
  }

  function onTabKeydown(ev) {
    const ids = Object.keys(tabMap);
    const current = ids.indexOf(ev.currentTarget.dataset.testid);
    let next = -1;
    if (ev.key === "ArrowRight") next = (current + 1) % ids.length;
    if (ev.key === "ArrowLeft") next = (current + ids.length - 1) % ids.length;
    if (ev.key === "Home") next = 0;
    if (ev.key === "End") next = ids.length - 1;
    if (next < 0) return;
    ev.preventDefault();
    switchTab(ids[next], true);
  }

  function openConfirm(message, details, fn) {
    state.pendingAction = fn;
    state.confirmOpener = state.busy && state.lastTrigger ? state.lastTrigger : document.activeElement;
    const msgEl = document.getElementById("confirmMessage");
    const listEl = document.getElementById("confirmDetails");
    const overlay = document.getElementById("confirmOverlay");
    if (msgEl) msgEl.textContent = message;
    if (listEl) {
      listEl.textContent = "";
      (details || []).forEach(function (line) {
        const li = document.createElement("li");
        li.textContent = line;
        listEl.appendChild(li);
      });
      listEl.hidden = !details || details.length === 0;
    }
    if (overlay) overlay.hidden = false;
    const headerEl = document.querySelector(".topbar");
    const mainEl = document.querySelector("main.content");
    if (headerEl) headerEl.classList.add("has-focus-dim");
    if (mainEl) mainEl.classList.add("has-focus-dim");
    const cancelBtn = byTestId("confirm.cancel_btn");
    if (cancelBtn) cancelBtn.focus();
  }

  function closeConfirm() {
    state.pendingAction = null;
    const overlay = document.getElementById("confirmOverlay");
    if (overlay) overlay.hidden = true;
    const headerEl = document.querySelector(".topbar");
    const mainEl = document.querySelector("main.content");
    if (headerEl) headerEl.classList.remove("has-focus-dim");
    if (mainEl) mainEl.classList.remove("has-focus-dim");
    if (state.confirmOpener && typeof state.confirmOpener.focus === "function") {
      state.confirmOpener.focus();
    }
    state.confirmOpener = null;
  }

  function onConfirmKeydown(ev) {
    const overlay = document.getElementById("confirmOverlay");
    if (!overlay || overlay.hidden) return;
    if (ev.key === "Escape") {
      ev.preventDefault();
      closeConfirm();
      return;
    }
    if (ev.key !== "Tab") return;
    const cancelBtn = byTestId("confirm.cancel_btn");
    const proceedBtn = byTestId("confirm.proceed_btn");
    const active = document.activeElement;
    if (ev.shiftKey && active === cancelBtn) {
      ev.preventDefault();
      proceedBtn.focus();
    } else if (!ev.shiftKey && active === proceedBtn) {
      ev.preventDefault();
      cancelBtn.focus();
    } else if (active !== cancelBtn && active !== proceedBtn) {
      ev.preventDefault();
      cancelBtn.focus();
    }
  }

  async function saveConfig() {
    const res = await apiPost("/api/config", { sections: state.sections });
    if (!res.ok) throw new Error(res.output || "Could not save config.yaml.");
    return res;
  }

  async function fetchPlan() {
    await saveConfig();
    const res = await apiPost("/api/setup/preview", {});
    appendLog(res.output || "");
    if (!res.ok || !res.plan) {
      const card = document.getElementById("tweaksDiffCard");
      if (card) card.hidden = true;
      setStatus("Preview failed. Nothing was changed. See the Execution Log.", true);
      return null;
    }
    renderPlan(res.plan);
    return res.plan;
  }

  async function refreshSnapshots() {
    const snaps = await apiGet("/api/snapshots");
    renderSnapshots(snaps.snapshots || []);
  }

  function applyTheme(theme) {
    const root = document.documentElement;
    const toggle = byTestId("header.theme_toggle");
    if (theme === "light") {
      root.setAttribute("data-theme", "light");
    } else {
      root.removeAttribute("data-theme");
    }
    if (toggle) {
      toggle.classList.add("ui-icon-morph");
      toggle.classList.add("is-morphing");
      toggle.textContent = theme === "light" ? "Dark Theme" : "Light Theme";
      window.setTimeout(function () {
        toggle.classList.remove("is-morphing");
      }, 90);
    }
  }

  function currentTheme() {
    return document.documentElement.getAttribute("data-theme") === "light" ? "light" : "dark";
  }

  function renderHealth(health) {
    state.health = health;
    const footer = document.getElementById("appFooter");
    if (footer) {
      footer.textContent = "Sane Windows " + health.version + " | " +
        (health.isAdmin ? "Administrator" : "Standard user") + " | Workspace: " + health.workspaceDisplay;
    }
    const banner = document.getElementById("adminBanner");
    if (banner) banner.hidden = Boolean(health.isAdmin);
    const preferred = health.theme || (window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
    applyTheme(preferred);
  }

  async function refreshInitialData() {
    renderHealth(await apiGet("/api/health"));
    const cfg = await apiGet("/api/config");
    state.sections = cfg.sections || [];
    renderTweaks();
    await refreshSnapshots();
  }

  document.addEventListener("DOMContentLoaded", function () {
    Object.keys(tabMap).forEach(function (tabId) {
      const btn = byTestId(tabId);
      btn.addEventListener("click", function () { switchTab(tabId, false); });
      btn.addEventListener("keydown", onTabKeydown);
    });

    byTestId("header.theme_toggle").addEventListener("click", function () {
      const next = currentTheme() === "light" ? "dark" : "light";
      applyTheme(next);
      apiPost("/api/prefs", { theme: next }).catch(function () { return null; });
    });

    byTestId("tweaks.search_input").addEventListener("input", function (ev) {
      state.filter = ev.target.value || "";
      renderTweaks();
    });

    byTestId("tweaks.save_btn").addEventListener("click", function () {
      runAction("Save failed. config.yaml was not changed.", async function () {
        await saveConfig();
        setStatus("Saved config.yaml.");
        pulseConfirm("tweaks.save_btn");
      });
    });

    const moreMenu = document.getElementById("moreOptionsMenu");
    if (moreMenu) {
      const exportBtn = document.createElement("button");
      exportBtn.type = "button";
      exportBtn.className = "btn-secondary";
      exportBtn.textContent = "Export config.yaml";
      exportBtn.addEventListener("click", function () {
        const lines = [];
        (state.sections || []).forEach(function (sec) {
          lines.push(sec.name + ":");
          (sec.settings || []).forEach(function (s) {
            lines.push("  " + s.key + ": " + (s.enabled ? "true" : "false"));
          });
          (sec.lists || []).forEach(function (l) {
            lines.push("  " + l.key + ":");
            (l.items || []).forEach(function (it) {
              lines.push("    - " + JSON.stringify(String(it)));
            });
          });
        });
        const yamlText = lines.join("\n") + "\n";
        const blob = new Blob([yamlText], { type: "text/yaml;charset=utf-8" });
        const blobUrl = URL.createObjectURL(blob);
        const dl = document.createElement("a");
        dl.href = blobUrl;
        dl.download = "config.yaml";
        dl.click();
        URL.revokeObjectURL(blobUrl);
        setStatus("Exported config.yaml profile.");
      });
      moreMenu.appendChild(exportBtn);
    }

    byTestId("tweaks.preview_btn").addEventListener("click", function () {
      runAction("Preview failed. Nothing was changed.", async function () {
        setStatus("Comparing checked settings with this PC...");
        const plan = await fetchPlan();
        if (plan) setStatus("Preview complete: " + plan.changes.length + " change(s) planned. Nothing was applied.");
      });
    });

    byTestId("tweaks.apply_btn").addEventListener("click", function () {
      runAction("Preview failed. Nothing was changed.", async function () {
        setStatus("Comparing checked settings with this PC...");
        const plan = await fetchPlan();
        if (!plan) return;
        if (plan.changes.length === 0) {
          setStatus("Nothing to apply. Every checked setting already matches this PC.");
          return;
        }
        const manual = plan.changes.filter(function (row) { return !row.reversible; }).length;
        const message = "Apply " + plan.changes.length + " change(s) to Windows? A snapshot is saved first." +
          (manual > 0 ? " " + manual + " change(s) marked Manual are not undone by Revert." : "");
        const details = plan.changes.map(function (row) {
          return (row.description || row.setting) + ": " + row.current + " -> " + row.desired + (row.reversible ? "" : " (Manual undo)");
        });
        openConfirm(message, details, function () {
          return runAction("Apply failed. See the Execution Log.", async function () {
            setStatus("Saving snapshot and applying changes...");
            const res = await apiPost("/api/setup/apply", {});
            appendLog(res.output || "");
            setStatus(res.ok ? "Changes applied and snapshot saved. Sign out or restart Explorer to see shell updates." : "Apply failed. See the Execution Log.", !res.ok);
            await refreshSnapshots();
          });
        });
      });
    });

    byTestId("tweaks.revert_btn").addEventListener("click", function () {
      const snap = document.getElementById("tweaks.snapshot_select").value;
      if (!snap) {
        setStatus("No snapshot to revert to. Apply creates one.", true);
        return;
      }
      openConfirm("Restore the settings recorded in " + snap + "? Removed apps are not reinstalled.", [], function () {
        return runAction("Revert failed. See the Execution Log.", async function () {
          setStatus("Reverting to " + snap + "...");
          const res = await apiPost("/api/setup/revert", { snapshot: snap });
          appendLog(res.output || "");
          setStatus(res.ok ? "Snapshot restored." : "Revert was incomplete. See the Execution Log.", !res.ok);
        });
      });
    });

    const minAgeInput = document.getElementById("cleanup.min_age_input");
    const minAgeSlider = document.getElementById("cleanup.min_age_slider");
    function readMinAge() {
      const raw = Math.round(Number(minAgeInput.value));
      return Number.isFinite(raw) ? Math.max(0, Math.min(365, raw)) : 0;
    }
    minAgeSlider.addEventListener("input", function () {
      minAgeInput.value = minAgeSlider.value;
    });
    minAgeInput.addEventListener("input", function () {
      minAgeSlider.value = String(readMinAge());
    });
    minAgeInput.addEventListener("change", function () {
      minAgeInput.value = String(readMinAge());
    });
    minAgeInput.addEventListener("wheel", function (ev) {
      if (document.activeElement === minAgeInput) ev.preventDefault();
    }, { passive: false });

    byTestId("cleanup.select_all").addEventListener("change", function (ev) {
      const checked = Boolean(ev.target.checked);
      state.cleanupItems.forEach(function (item) { item.selected = checked; });
      document.querySelectorAll(".cleanup-row-check").forEach(function (el) { el.checked = checked; });
      updateCleanupSummary();
    });

    byTestId("cleanup.scan_btn").addEventListener("click", function () {
      runAction("Scan failed. Nothing was deleted.", async function () {
        setStatus("Scanning caches. Nothing is deleted...");
        const res = await apiPost("/api/cleanup/scan", { minAgeDays: readMinAge() });
        appendLog(res.output || "");
        renderCleanupTable(res.items || []);
        setStatus(res.ok ? "Scan complete (" + (res.totalSize || "0 B") + " measured). Review the selection before cleaning." : "Scan failed. Nothing was deleted. See the Execution Log.", !res.ok);
      });
    });

    byTestId("cleanup.clean_btn").addEventListener("click", function () {
      const days = readMinAge();
      const selected = state.cleanupItems.filter(function (it) { return it.selected; });
      if (selected.length === 0) {
        setStatus("Scan first, then select at least one target.", true);
        return;
      }
      const details = selected.map(function (it) {
        return it.name + (it.risk !== "low" ? " (Review: " + it.effect + ")" : "");
      });
      const ageNote = days > 0 ? " Folder targets keep files newer than " + days + " day(s). Command targets ignore the age filter." : "";
      openConfirm("Permanently clean " + selected.length + " target(s)? This cannot be undone." + ageNote, details, function () {
        return runAction("Cleanup failed. See the Execution Log.", async function () {
          setStatus("Cleaning " + selected.length + " target(s)...");
          const res = await apiPost("/api/cleanup/run", { minAgeDays: days, targetIds: selected.map(function (it) { return it.id; }) });
          appendLog(res.output || "");
          renderCleanupTable([]);
          setStatus(res.ok ? "Cleanup finished. Scan again to see what is left." : "Cleanup failed or was incomplete. See the Execution Log.", !res.ok);
        });
      });
    });

    byTestId("tooling.refresh_btn").addEventListener("click", function () {
      runAction("Tooling inspection failed.", refreshToolingDiagnostics);
    });

    byTestId("tooling.install_btn").addEventListener("click", function () {
      openConfirm("Install every missing developer tool with winget, scoop or choco? This downloads and runs installers.", [], function () {
        return runAction("Tooling install failed.", function () { return runToolingAction("install", ""); });
      });
    });

    byTestId("tooling.update_btn").addEventListener("click", function () {
      openConfirm("Update every installed developer tool to its latest version?", [], function () {
        return runAction("Tooling update failed.", function () { return runToolingAction("update", ""); });
      });
    });

    byTestId("log.clear_btn").addEventListener("click", function () {
      appendLog("Ready.");
    });

    byTestId("confirm.cancel_btn").addEventListener("click", closeConfirm);
    byTestId("confirm.proceed_btn").addEventListener("click", async function () {
      const fn = state.pendingAction;
      closeConfirm();
      if (fn) await fn();
    });
    document.addEventListener("keydown", onConfirmKeydown);

    updateCleanupSummary();
    refreshInitialData().catch(function (err) {
      reportFailure("Unable to load the workspace. Close this window and start Sane Windows again.", err);
    });

    window.setInterval(function () {
      apiGet("/api/health").catch(function () { return null; });
    }, 10000);
  });
})();
