import { v_flex } from "gpui-base";

export const agentsPage = {
  agents(t) {
    const on = this.person.resume_agents !== false;
    return v_flex().w_full().gap(26)
      .child(this.group(t, "After a restart", [
        this.row(
          t,
          "Reopen agents, experimental",
          "When your computer restarts, Claude Code and Codex come back in their panes, in the same conversation.",
          this.toggle(t, "st-resume-agents", on, (_e, cx) =>
            this.change((p) => {
              if (on) p.resume_agents = false;
              else delete p.resume_agents;
            }, cx, "resume_agents"),
          ),
          "resume_agents",
        ),
      ], "Adds a hook to each agent's own settings on this computer. Agents already open join in at your next message. Codex asks you once to trust the hook."));
  },
};