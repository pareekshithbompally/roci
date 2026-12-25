# 0042. People is who the user works with; names heard stay with their meeting

Status: accepted, 2026-12-25.

## Context
Every name a summary heard became a person, organization or project. A video's author or someone only talked about sat
beside colleagues, a flag (`prominent`) hid some of them under Others, and a first name could join two people.

## Decision
- **The AI never puts anyone in People.** A calendar invitation, the user, or the user's yes to a suggestion does. There
  is no "is in People" flag: an entity in the graph is in People.
- What a summary hears is kept by meeting in SQL (`meeting_names`, `meeting_relations`). `knowledge::link_meeting` is the
  one place that turns it into links, by the user's word first, then the invitation, the full name in that meeting, and
  the names People go by. It never makes an entity.
- What the user says a name is holds for that meeting only, and lives through a redo, a correction and a restore.
- Removing an entity deletes the memories about it, as a memory about no one means the user. Its names go to
  `dismissed_names`, so an invitation doesn't bring it back; adding or linking it does.
- Roci suggests changes with `roci_people`: up to 20 on one approval, each with its reason and a tick. Each is checked
  when proposed and again when saved, and the ones that can't be saved say why.
- The upgrade to schema v36 keeps an entity the user edited, linked, remembered something about or was invited with.
  The rest become names in their meetings.

## Consequences
- No screen, search or tool filters People: the gate is the one write.
- A new user without a calendar starts with an empty People, so the page says how people get there and offers a review.
- Two people who share a first name are never guessed between: the name stays unlinked until someone says.
