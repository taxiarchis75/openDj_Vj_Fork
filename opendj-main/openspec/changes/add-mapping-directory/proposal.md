# Proposal

Planned for: **v1.0 · Ready for any DJ switching over** (issue #1394, a user request, 2026-12-05). Builds on add-open-mapping-spec (#1393).

## Why

DJs change their mappings all the time and share them on forums, Discord and Reddit, where files get lost and nobody knows which ones work. openDJ ships official mappings (Mixxx's and its own, with a page per controller on opendj.app since add-controller-downloads), but there is no place for the DJ's own versions. Once the mapping format is an open spec with a validator (add-open-mapping-spec), a directory can check every file before anyone downloads it.

## What Changes

- **Mappings on the Gear pages.** The directory lives in the Gear page (`opendj.app/gear/`), which already lists every controller with its brand, category, status and picture from `website/tools/gear.py`. Each gear tile shows how many community mappings it has and their best rating, and the Gear filters gain "Has community mappings". Each controller gets its own page, `opendj.app/gear/<controller>/` (same slug as today's gear entries and docs pages), with the **official** mapping first, then **community** mappings sorted by rating and recent "works for me" reports. Controllers marked Coming soon can collect community mappings too, which shows where help is wanted.
- **Mapping page:** name, author, short description, the controller and openDJ versions it was tested with, what it changes compared with the official mapping (a row-by-row diff by control name), a picture of the controller with the changed controls marked, ratings, "works for me" reports, comments, and the licence. A **Download** button gives one self-contained `.opendj-mapping` (an override when it is based on an official mapping).
- **Submitting:** sign in with GitHub; upload a `.opendj-mapping`, a Mixxx mapping or a file from another app (converted on the server with the same tools as `opendj mapping convert`); write a description (up to 500 characters) and pick the controller. The file is **validated** against the spec's schema and the reference reader, and the submitter sees the report (errors block publishing; rows that didn't convert are listed) before publishing. Submissions are licensed GPL-2.0-or-later, like the bundled mappings, so a good one can become official.
- **Code review for scripts:** a mapping that is only bindings, openDJscript lines and modifiers publishes once it validates. A mapping that carries JavaScript waits for a maintainer to review it, and its page says it contains a script.
- **Ratings and comments:** signed-in users rate 1 to 5 stars (one rating each, changeable) and can add a "works for me" report with their controller and openDJ version. Comments are plain text with replies. Authors can publish new versions; ratings stay with the mapping, reports with the version.
- **Ideas taken from DJ TechTools Maps** (maps.djtechtools.com, reviewed 2026-12-05):
  - **Make an edit**: start a new mapping from someone else's, shown as "based on" with a link back, so variants form a family instead of copies.
  - **Release notes per version**, older versions kept downloadable, and comments grouped by version.
  - **Follow a mapping** to hear about new versions (GitHub sign-in, no email kept: shown in the user's directory page and, later, the app).
  - **Trending, Top rated, Most downloaded and Recent** tabs on each controller page and the directory home.
  - **Author pages**: their mappings, member since, total downloads.
- **Done better than DJ TechTools Maps:**
  - Downloading needs no account; only submitting, rating and commenting do.
  - One controller list, the Gear page's, so the same controller can't appear under two spellings.
  - Drafts stay private until published, so test uploads never show.
  - Counts on lists and pages come from the same numbers.
  - Each mapping states its licence and the openDJ version it was last checked with; one not updated or confirmed for two major versions is marked possibly out of date.
- **Moderation:** anyone can report a mapping or comment; maintainers have a queue to hide, restore or remove; rate limits and a bot check on submit and comment.
- **Promote to official:** a maintainer action that opens a pull request adding the mapping to `res/controllers`, crediting the author.
- **In the app:** the controller's menu in Settings › Controllers links to its directory page; downloaded files open with Add mapping from file (add-controller-downloads).

## Out of scope

- Browsing or downloading directory mappings inside the app (openDJ Lite can't fetch code; the full app may come later).
- Accounts other than GitHub sign-in.
- Paid mappings, and mappings for other apps' formats.
- Device files from the community (they come through pull requests, since they describe hardware for everyone).
