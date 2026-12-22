# 0037. Skills replace saved prompts

Status: accepted, 2026-12-22.

## Context
A saved prompt was a name and a text, kept inside the Personalization setting and used only by typing "/". Chat couldn't know when one fitted, and nothing could be shared as a file.

## Decision
- A skill is one document that says how to do a job: a name, when to use it, and instructions. Each is a row in `skills` (schema v32), owned by `core::skills`.
- Chat's prompt lists only the names and descriptions of the skills turned on; `roci_skill` reads the instructions when one fits. A skill without a description is only offered by "/".
- A skill gives no permission. What it asks for goes through the same tools and approvals as anything else.
- The app's own skills have fixed ids and are rewritten at launch, keeping whether they are on. They can be turned off or duplicated, not edited or deleted.
- Files use the open `SKILL.md` format. An import takes the instructions only and says what it leaves out (scripts, other files); its other header fields are kept for export.
- The upgrade moves saved prompts into `skills`, with no description. If they can't be read they stay where they are.
- `roci_settings` no longer edits prompts: `roci_skill` is the one tool that does.

## Consequences
- A moved prompt works by "/" as before, and chat picks it once the user says when to use it.
- A skill that depends on its scripts may not work fully here.
