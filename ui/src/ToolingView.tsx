import React from "react";
import * as stylex from "@stylexjs/stylex";
import { EmptyState } from "@dontkwo/astryx-ui";
import { appStyles, sx } from "./styles";
import type { ToolStatus } from "./types";

export function ToolingView({
  tools,
  busy,
  onRefresh,
  onInstallAll,
  onUpdateAll,
  onRunSingle,
}: {
  tools: ToolStatus[];
  busy: boolean;
  onRefresh: () => void;
  onInstallAll: () => void;
  onUpdateAll: () => void;
  onRunSingle: (tool: string, mode: "install" | "update") => void;
}): React.ReactElement {
  return (
    <section id="panelTooling" aria-label="Tooling Diagnostics">
      <div {...stylex.props(appStyles.toolbar)}>
        <div {...stylex.props(appStyles.actionRow)}>
          <button
            type="button"
            data-testid="tooling.refresh_btn"
            disabled={busy}
            onClick={onRefresh}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Refresh Status
          </button>
          <button
            type="button"
            data-testid="tooling.install_btn"
            disabled={busy}
            onClick={onInstallAll}
            {...stylex.props(appStyles.primaryBtn)}
          >
            Install Missing
          </button>
          <button
            type="button"
            data-testid="tooling.update_btn"
            disabled={busy}
            onClick={onUpdateAll}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Update Installed
          </button>
        </div>
      </div>

      {tools.length === 0 ? (
        <EmptyState
          title="Tooling status not loaded"
          hint="Click Refresh Status to inspect Git, uv, Python, pnpm, npm, Cargo, Docker, WSL, grep, and nano."
        />
      ) : (
        <div {...sx("ui-rubber-scroll", appStyles.tableWrap)}>
          <table {...stylex.props(appStyles.table)}>
            <thead>
              <tr>
                <th scope="col" {...stylex.props(appStyles.th)}>Tool</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Status</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Path</th>
                <th scope="col" {...stylex.props(appStyles.th)}>Action</th>
              </tr>
            </thead>
            <tbody>
              {tools.map((t) => {
                const installed = t.status.toLowerCase() === "installed";
                return (
                  <tr key={t.tool}>
                    <td {...stylex.props(appStyles.td)}>{t.tool}</td>
                    <td {...stylex.props(appStyles.td)}>
                      <span {...stylex.props(installed ? appStyles.badgeRevert : appStyles.badgeManual)}>
                        {t.status}
                      </span>
                    </td>
                    <td {...stylex.props(appStyles.td)}>{t.path || "Not found on PATH"}</td>
                    <td {...stylex.props(appStyles.td)}>
                      <button
                        type="button"
                        data-testid={`tooling.item.${t.tool}`}
                        data-action="tool"
                        disabled={busy}
                        onClick={() => onRunSingle(t.tool, installed ? "update" : "install")}
                        {...stylex.props(appStyles.secondaryBtn)}
                      >
                        {installed ? "Update" : "Install"}
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
