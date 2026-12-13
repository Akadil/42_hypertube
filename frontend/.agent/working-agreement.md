# Working agreement

How to work with this user. Read once per session.

## Who and why
The user is learning, and wants this project to be a **practice and a reusable template** for future frontend projects.
So: follow production best practices, **never silently take a shortcut**, and name trade-offs and limitations plainly.

## How to collaborate
- **Big or architectural change:** restate the task and wait for agreement before starting. Propose a recommendation (put it
  first) and ask; the user usually answers "go with recommended".
- **Small, clearly scoped change:** just do it. Don't ask permission for obvious defaults; mention what you chose.
- Don't narrate options you won't pursue. Give a recommendation, not a survey.
- Reply in the language the user writes in, concisely; lead with the outcome. Explain *why* for non-obvious decisions.
- Report honestly: say what you verified and what you did not (e.g. "built and linted, not opened in a browser").
  If a check failed or was skipped, say so.

## Decisions already made (don't re-litigate)
React + Vite + TypeScript + Tailwind · Docker/nginx for prod · mock mode for backend-less dev · Feature-Sliced Design ·
HttpOnly cookie sessions + CSRF (no token in JS-readable storage) · TanStack Query · react-i18next (en default, fr) ·
oxlint for code + eslint-plugin-boundaries for architecture · Vitest + Testing Library.
**The video player stays a placeholder in mock mode** (no sample video file).

## Git
- **Never commit or push unless asked.** Nothing from this work is committed yet.
- `CLAUDE.md` is git-ignored on purpose (it only points at `AGENT.md`); `AGENT.md`, `docs/` and `.agent/` are meant to be committed.
- Commit trailer, when asked to commit: `Co-Authored-By: Claude <model> <noreply@anthropic.com>`.
- Secrets: `.env` is git-ignored and permission-protected — **do not read it**; document variables in `.env.example`.

## Definition of done
- `npm run check` passes (oxlint + architecture lint + tests + build).
- New behaviour has a test; security-relevant behaviour always does.
- No console errors/warnings (eliminatory for the school subject).
- Strings added to **both** `en.json` and `fr.json` of the owning slice.
- API change → update `../openapi.yaml` first, then `npm run gen:api`.
- No secrets committed; no `dangerouslySetInnerHTML`; nothing credential-like in browser storage.
- Docs updated when behaviour or structure changes (`docs/roadmap.md` status especially).
