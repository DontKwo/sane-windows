import React from "react";
import * as stylex from "@stylexjs/stylex";
import { ExpandMorph } from "@dontkwo/astryx-ui";
import { appStyles, sx } from "./styles";
import type { PlanResult, PlannedChange, SkippedChange } from "./types";

function formatSkippedNote(item: SkippedChange): string {
  return `${item.setting} (${item.reason})`;
}

export function PlanDiffDrawer({
  plan,
  open,
  onClose,
}: {
  plan: PlanResult | null;
  open: boolean;
  onClose: () => void;
}): React.ReactElement | null {
  if (!plan || !open) {
    return null;
  }

  const skippedSummary: string = plan.skipped.map(formatSkippedNote).join(", ");

  return (
    <ExpandMorph open={open}>
      <section id="tweaksDiffCard" aria-label="Planned registry and system changes" {...stylex.props(appStyles.sectionBlock)}>
        <div {...stylex.props(appStyles.toolbar)}>
          <strong {...stylex.props(appStyles.sectionTitle)}>
            Planned Changes ({plan.changes.length})
          </strong>
          <button
            type="button"
            data-testid="plan.dismiss_btn"
            onClick={onClose}
            {...stylex.props(appStyles.secondaryBtn)}
          >
            Dismiss Preview
          </button>
        </div>

        {plan.changes.length === 0 ? (
          <p>All selected settings already match the target machine state.</p>
        ) : (
          <div id="tweaksDiffHost" {...sx("ui-rubber-scroll", appStyles.tableWrap)}>
            <table {...stylex.props(appStyles.table)}>
              <thead>
                <tr>
                  <th scope="col" {...stylex.props(appStyles.th)}>Category</th>
                  <th scope="col" {...stylex.props(appStyles.th)}>Setting</th>
                  <th scope="col" {...stylex.props(appStyles.th)}>Target</th>
                  <th scope="col" {...stylex.props(appStyles.th)}>Current</th>
                  <th scope="col" {...stylex.props(appStyles.th)}>Desired</th>
                  <th scope="col" {...stylex.props(appStyles.th)}>Undo</th>
                </tr>
              </thead>
              <tbody>
                {plan.changes.map((c: PlannedChange, idx: number) => (
                  <tr key={`${c.category}.${c.setting}.${idx}`}>
                    <td {...stylex.props(appStyles.td)}>{c.category}</td>
                    <td {...stylex.props(appStyles.td)}>{c.description}</td>
                    <td {...stylex.props(appStyles.td)}>{c.target || "-"}</td>
                    <td {...stylex.props(appStyles.td)}>{c.current}</td>
                    <td {...stylex.props(appStyles.td)}>{c.desired}</td>
                    <td {...stylex.props(appStyles.td)}>
                      <span {...sx(c.reversible ? "badge badge-revert" : "badge badge-manual", c.reversible ? appStyles.badgeRevert : appStyles.badgeManual)}>
                        {c.reversible ? "Revert" : "Manual"}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {plan.skipped.length > 0 && (
          <div data-testid="tweaks.skipped_note" {...stylex.props(appStyles.settingDesc)}>
            <span>{`Skipped ${plan.skipped.length} - ${skippedSummary}`}</span>
          </div>
        )}
      </section>
    </ExpandMorph>
  );
}
