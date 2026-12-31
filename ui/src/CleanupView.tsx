import React from "react";
import * as stylex from "@stylexjs/stylex";
import { EmptyState, useConfirmPulse } from "@dontkwo/astryx-ui";
import { appStyles, sx } from "./styles";
import type { CleanupItem } from "./types";

export function CleanupView({
  items,
  totalSize,
  minAgeDays,
  onMinAgeChange,
  onScan,
  onClean,
  onToggleItem,
  onToggleAll,
  busy,
}: {
  items: CleanupItem[];
  totalSize: string;
  minAgeDays: number;
  onMinAgeChange: (days: number) => void;
  onScan: () => void;
  onClean: () => void;
  onToggleItem: (id: string, checked: boolean) => void;
  onToggleAll: (checked: boolean) => void;
  busy: boolean;
}): React.ReactElement {
  const selectedCount = items.filter((i) => i.selected).length;
  const allSelected = items.length > 0 && selectedCount === items.length;
  const cleanPulse = useConfirmPulse();
  const cleanBtnSx = stylex.props(appStyles.dangerBtn);

  return (
    <section id="panelCleanup" aria-label="Disk Cleanup">
      <div {...stylex.props(appStyles.toolbar)}>
        <div {...stylex.props(appStyles.actionRow)}>
          <label htmlFor="cleanup.min_age" {...stylex.props(appStyles.settingName)}>
            Min Age (days)
          </label>
          <input
            id="cleanup.min_age"
            data-testid="cleanup.min_age"
            type="number"
            min={0}
            max={365}
            value={minAgeDays}
            onWheel={(e) => (e.currentTarget as HTMLInputElement).blur()}
            onChange={(e) => onMinAgeChange(Math.max(0, Number.parseInt(e.target.value || "0", 10) || 0))}
            {...stylex.props(appStyles.numField)}
          />
          <button
            type="button"
            data-testid="cleanup.scan_btn"
            disabled={busy}
            onClick={onScan}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Scan Caches
          </button>
        </div>

        <div {...stylex.props(appStyles.actionRow)}>
          <label {...stylex.props(appStyles.actionRow)}>
            <input
              type="checkbox"
              data-testid="cleanup.select_all"
              disabled={busy || items.length === 0}
              checked={allSelected}
              onChange={(e) => onToggleAll(e.target.checked)}
              {...stylex.props(appStyles.checkbox)}
            />
            <span>Select All</span>
          </label>
          <button
            type="button"
            data-testid="cleanup.clean_btn"
            data-pulse={cleanPulse.pulseProps["data-pulse"]}
            style={cleanBtnSx.style}
            className={[cleanBtnSx.className, cleanPulse.pulseProps.className].filter(Boolean).join(" ")}
            data-locked={selectedCount === 0 ? "true" : "false"}
            disabled={busy || selectedCount === 0}
            onClick={() => {
              cleanPulse.triggerPulse();
              onClean();
            }}
          >
            Clean Selected
          </button>
        </div>
      </div>

      <p id="cleanupSelectionSummary" {...stylex.props(appStyles.settingDesc)}>
        {items.length > 0
          ? `${selectedCount} of ${items.length} selected (${totalSize} reclaimable)`
          : "Scan caches to measure safe reclaimable space before cleaning."}
      </p>

      {items.length === 0 ? (
        <EmptyState
          title="No cleanup scan results yet"
          hint="Run Scan Caches to measure temporary files, package stores, and browser caches without deleting anything."
        />
      ) : (
        <div {...sx("ui-rubber-scroll", appStyles.tableWrap)}>
          <table {...stylex.props(appStyles.table)}>
            <thead>
              <tr>
                <th scope="col" {...stylex.props(appStyles.th)}>Clean</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Target</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Category</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Size</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Risk</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Effect</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr key={item.id}>
                  <td {...stylex.props(appStyles.td)}>
                    <input
                      type="checkbox"
                      data-testid={`cleanup.item.${item.id.replace(/-/g, "_")}`}
                      data-target-id={item.id}
                      aria-label={`Select ${item.name}`}
                      checked={item.selected}
                      onChange={(e) => onToggleItem(item.id, e.target.checked)}
                      {...stylex.props(appStyles.checkbox)}
                    />
                  </td>
                  <td {...stylex.props(appStyles.td)}>{item.name}</td>
                  <td {...stylex.props(appStyles.td)}>{item.category}</td>
                  <td {...stylex.props(appStyles.td)}>{item.sizeLabel}</td>
                  <td {...stylex.props(appStyles.td)}>
                    <span {...sx(item.risk === "low" ? "badge badge-revert" : "badge badge-review", item.risk === "low" ? appStyles.badgeRevert : appStyles.badgeManual)}>
                      {item.risk === "low" ? "Low" : "Review"}
                    </span>
                  </td>
                  <td {...stylex.props(appStyles.td)}>{item.effect}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
