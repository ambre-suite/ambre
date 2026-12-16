# Security policy

Ambre is end-to-end encrypted, and its relay is blind by design. A flaw that breaks either promise
reaches every user of a release. This file says how to report one, and how the project keeps an
audit private until its findings are fixed.

## Report a vulnerability

Report a vulnerability in private, never in a public issue, a pull request or a discussion.

1. Open the **Security** tab of the repository on GitHub, then **Report a vulnerability**. GitHub
   opens a private advisory that only the maintainers and you can read.
2. State the commit or the release you ran, the steps that reproduce the flaw, and what an attacker
   gains.
3. Keep the details private until the advisory is published.

The maintainers answer within 7 days. They fix the flaw in the advisory, and publish the advisory
with the release that carries the fix. The advisory credits the reporter, unless the reporter asks
for no credit.

A flaw in a third-party crate or image goes to its own project. Tell the maintainers here as well
when Ambre ships the affected version.

## Audits after a release

The files under `audits/` name each finding with its file, its line and its scenario. Before the
first release, no user runs the code, so the project publishes each audit when it is written. From
the first release on, an audit published before its fix would disclose a flaw that users run. The
procedure below applies from that release:

1. A new audit is written in a private security advisory of the repository, never in `audits/`.
   Each finding of the audit is one item of the advisory, with its severity.
2. Each finding is fixed in the private fork of that advisory, under a contract row. A finding that
   needs no fix is answered in writing in the advisory.
3. A release ships the fixes. The advisory is then published, and the audit is copied into
   `audits/` with the date of that release.
4. A finding that stays open at that release stays in the advisory. The audit lands in `audits/`
   without it, and the advisory names the finding until its fix ships.

A finding of low severity that no attacker reaches may be published at once. The advisory states
why, in one sentence.
