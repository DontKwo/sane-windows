import React, { useState } from "react";
import * as stylex from "@stylexjs/stylex";
import { EmptyState, useConfirmPulse } from "@dontkwo/astryx-ui";
import { PlanDiffDrawer } from "./PlanDiffDrawer";
import { appStyles, sx } from "./styles";
import type { CategorySpec, PlanResult, SaneConfig } from "./types";

function ListEditor({
  testId,
  title,
  warning,
  items,
  placeholder,
  onChange,
}: {
  testId: string;
  title: string;
  warning?: string;
  items: string[];
  placeholder: string;
  onChange: (next: string[]) => void;
}): React.ReactElement {
  const [draft, setDraft] = useState("");

  function addItem(): void {
    const clean = draft.trim();
    if (!clean || items.some((x) => x.toLowerCase() === clean.toLowerCase())) {
      return;
    }
    onChange([...items, clean]);
    setDraft("");
  }

  return (
    <div data-list={testId} {...stylex.props(appStyles.listEditor)}>
      <strong className="list-editor-title">{title}</strong>
      {warning && <span {...sx("list-warning", appStyles.settingDesc)}>{warning}</span>}
      <div {...stylex.props(appStyles.chips)}>
        {items.map((item) => (
          <span key={item} data-chip={item.toLowerCase().replace(/[^a-z0-9]+/g, "_")} {...stylex.props(appStyles.chip)}>
            <span>{item}</span>
            <button
              type="button"
              data-testid="list_editor.remove"
              aria-label={`Remove ${item}`}
              onClick={() => onChange(items.filter((x) => x !== item))}
              {...stylex.props(appStyles.chipRemoveBtn)}
            >
              ×
            </button>
          </span>
        ))}
      </div>
      <div {...stylex.props(appStyles.actionRow)}>
        <input
          type="text"
          data-testid="list_editor.input"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder={placeholder}
          aria-label={title}
          {...sx("list-add-input", appStyles.searchInput)}
        />
        <button type="button" data-testid="list_editor.add" onClick={addItem} {...stylex.props(appStyles.secondaryBtn)}>
          Add
        </button>
      </div>
    </div>
  );
}

export function TweaksView({
  config,
  catalog,
  filterText,
  onFilterChange,
  onToggleSetting,
  onUpdateBloatware,
  onUpdateDefender,
  onUpdateDns,
  onPreview,
  onApply,
  onSaveConfig,
  busy,
  plan,
  planOpen,
  onClosePlan,
}: {
  config: SaneConfig;
  catalog: CategorySpec[];
  filterText: string;
  onFilterChange: (val: string) => void;
  onToggleSetting: (category: string, key: string, value: boolean) => void;
  onUpdateBloatware: (next: string[]) => void;
  onUpdateDefender: (next: string[]) => void;
  onUpdateDns: (provider: string) => void;
  onPreview: () => void;
  onApply: () => void;
  onSaveConfig: () => void;
  busy: boolean;
  plan: PlanResult | null;
  planOpen: boolean;
  onClosePlan: () => void;
}): React.ReactElement {
  const query = filterText.trim().toLowerCase();
  const applyPulse = useConfirmPulse();
  const applyBtnSx = stylex.props(appStyles.primaryBtn);

  const filteredSections = catalog
    .map((sec) => {
      const tweaks = sec.tweaks.filter(
        (t) =>
          !query
          || t.label.toLowerCase().includes(query)
          || t.description.toLowerCase().includes(query)
          || sec.label.toLowerCase().includes(query),
      );
      return { ...sec, tweaks };
    })
    .filter((sec) => sec.tweaks.length > 0 || (!query && sec.id === "network"));

  const readBool = (catId: string, key: string): boolean => {
    const section = config[catId as keyof SaneConfig];
    if (section && typeof section === "object" && key in section) {
      return Boolean((section as Record<string, unknown>)[key]);
    }
    return false;
  };

  return (
    <section id="panelTweaks" aria-label="System Tweaks">
      <div {...stylex.props(appStyles.toolbar)}>
        <input
          type="search"
          data-testid="tweaks.search_input"
          value={filterText}
          onChange={(e) => onFilterChange(e.target.value)}
          placeholder="Filter settings..."
          aria-label="Filter system tweaks"
          {...stylex.props(appStyles.searchInput)}
        />
        <div {...stylex.props(appStyles.actionRow)}>
          <button
            type="button"
            data-testid="tweaks.save_btn"
            aria-label="Save Configuration"
            disabled={busy}
            onClick={onSaveConfig}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Save
          </button>
          <button
            type="button"
            data-testid="tweaks.preview_btn"
            aria-label="Preview Changes"
            disabled={busy}
            onClick={onPreview}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Preview
          </button>
          <button
            type="button"
            data-testid="tweaks.apply_btn"
            aria-label="Snapshot and Apply"
            data-pulse={applyPulse.pulseProps["data-pulse"]}
            style={applyBtnSx.style}
            className={[applyBtnSx.className, applyPulse.pulseProps.className].filter(Boolean).join(" ")}
            disabled={busy}
            onClick={() => {
              applyPulse.triggerPulse();
              onApply();
            }}
          >
            Snapshot &amp; Apply
          </button>
        </div>
      </div>

      <PlanDiffDrawer plan={plan} open={planOpen} onClose={onClosePlan} />

      <div id="tweaksGrid" {...stylex.props(appStyles.grid)}>
        {filteredSections.length === 0 ? (
          <EmptyState
            title="No settings match your filter"
            hint="Clear the filter box to show all Windows tweak categories."
          />
        ) : (
          filteredSections.map((sec) => (
            <div key={sec.id} {...stylex.props(appStyles.sectionBlock)}>
              <h2 {...stylex.props(appStyles.sectionTitle)}>{sec.label}</h2>
              {sec.tweaks.map((t) => (
                <div key={`${sec.id}.${t.key}`} data-setting-key={`${sec.id}.${t.key}`} {...sx("setting-row", appStyles.settingRow)}>
                  <label {...stylex.props(appStyles.settingLabel)}>
                    <input
                      type="checkbox"
                      data-testid="tweaks.setting_toggle"
                      checked={readBool(sec.id, t.key)}
                      onChange={(e) => onToggleSetting(sec.id, t.key, e.target.checked)}
                      {...stylex.props(appStyles.checkbox)}
                    />
                    <span>
                      <span {...stylex.props(appStyles.settingName)}>
                        {t.label}
                        {!t.reversible && (
                          <span {...sx("badge badge-manual", appStyles.badgeManual)}>
                            Manual
                          </span>
                        )}
                      </span>
                      <span {...sx("setting-desc", appStyles.settingDesc)}>
                        {t.description}
                      </span>
                    </span>
                  </label>
                </div>
              ))}

              {sec.id === "ui_debloat" && (
                <ListEditor
                  testId="list.ui_debloat.bloatware_list"
                  title="Bloatware List"
                  items={config.ui_debloat.bloatware_list}
                  placeholder="Microsoft.BingNews"
                  onChange={onUpdateBloatware}
                />
              )}

              {sec.id === "developer" && (
                <ListEditor
                  testId="list.developer.defender_dev_exclusions"
                  title="Defender Process Exclusions"
                  warning="Security trade-off: Defender will not scan files opened by listed build tools."
                  items={config.developer.defender_dev_exclusions}
                  placeholder="cargo.exe"
                  onChange={onUpdateDefender}
                />
              )}

              {sec.id === "network" && (
                <div {...stylex.props(appStyles.settingRow)}>
                  <label htmlFor="tweaks.dns_select" {...stylex.props(appStyles.settingName)}>
                    Secure DNS Provider
                  </label>
                  <select
                    id="tweaks.dns_select"
                    data-testid="tweaks.dns_select"
                    value={config.network.secure_dns_provider ?? "off"}
                    onChange={(e) => onUpdateDns(e.target.value)}
                    {...stylex.props(appStyles.secondaryBtn)}
                  >
                    <option value="off">Unchanged (DHCP Default)</option>
                    <option value="cloudflare">Cloudflare (1.1.1.1)</option>
                    <option value="quad9">Quad9 (9.9.9.9)</option>
                  </select>
                </div>
              )}
            </div>
          ))
        )}
      </div>
    </section>
  );
}
