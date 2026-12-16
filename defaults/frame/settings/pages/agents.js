import { v_flex } from "gpui-base";

export const agentsPage = {
  agents(t) {
    // Both are on unless set to false.
    const toggle = (key, id) => {
      const on = this.person[key] !== false;
      return this.toggle(t, id, on, (_e, cx) =>
        this.change((p) => {
          if (on) p[key] = false;
          else delete p[key];
        }, cx, key),
      );
    };
    return v_flex().w_full().gap(26)
      .child(this.group(t, "Herdr", [
        this.row(
          t,
          "Sync with Herdr, experimental",
          "Show the same spaces, tabs and agents as the Herdr app. A change in one shows in the other; closing a pane closes it in both.",
          toggle("sync_herdr", "st-sync-herdr"),
          "sync_herdr",
        ),
      ], "Takes effect when you quit and reopen Herdr Advanced. Off: spaces and agents of its own."))
      .child(this.group(t, "After a restart", [
        this.row(
          t,
          "Reopen agents, experimental",
          "When your computer restarts, Claude Code and Codex come back in their panes, in the same conversation.",
          toggle("resume_agents", "st-resume-agents"),
          "resume_agents",
        ),
      ], "Adds a hook to each agent's own settings on this computer. Agents already open join in at your next message. Codex asks you once to trust the hook."));
  },
};