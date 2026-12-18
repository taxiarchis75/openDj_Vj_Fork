# Design

## Decisions (confirmed 2026-12-05)

| Question | Default in this plan | Why |
| --- | --- | --- |
| Sign-in | GitHub only | No passwords to keep; most mapping authors have an account; matches where official mappings live |
| Licence of submissions | GPL-2.0-or-later | Same as bundled mappings, so a community mapping can be promoted to official |
| Scripts | JavaScript mappings need maintainer review before they appear | They run code on DJs' computers |
| Ratings | 1-5 stars plus "works for me" reports per version | Stars say if people like it; reports say if it works on their gear and version |

## Where it runs

opendj.app is on Cloudflare Pages with Pages Functions and a D1 database (usage stats already use them).

- **Pages Functions** under `website/functions/api/mappings/`: list, get, submit, rate, report, comment, moderate.
- **D1** tables: `mappings`, `versions`, `ratings`, `reports_works`, `comments`, `flags`, `users` (GitHub id, login, role).
- **R2** bucket for the uploaded files and generated downloads.
- **Validation:** the `opendj-mapping` crate built to WebAssembly and run in the submit Function, so the site and the app use the same reader and schema. Conversion of other apps' files reuses the import readers from `opendj-controllers` through the same build where they have no MIDI or engine dependencies; otherwise the page asks the submitter to convert with `opendj mapping convert` first.
- **Pages:** part of the Gear page. `gear.py` keeps writing `gear.json` for the official entries; `gear.js` merges in counts and ratings from `/api/mappings/summary`. New pages `/gear/<controller>/` (official + community, using `slug()` from `website/tools/controllers.py`) and `/gear/<controller>/<mapping>/` (one mapping), plus `/gear/submit/`. A community mapping for a controller the Gear page doesn't list yet creates a "Community" entry, so the Gear page grows with the community.
- **Bot check:** Cloudflare Turnstile on submit and comment; per-user limits (for example 5 submissions and 30 comments a day).

## Privacy

Only the GitHub id, login and avatar are stored. No email. The privacy page lists the new data; a user can delete their account and comments (mappings stay under "former user" unless they ask for removal).

## Risks

- Moderation load: start with the review queue only for scripts and reports; widen if spam appears.
- Malicious scripts: review plus a clear "contains a script" label; the app's script sandbox (no file or network access) limits damage.
