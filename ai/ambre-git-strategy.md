# AMBRE -- GIT STRATEGY

> Governs every git operation an agent performs. When a rule and a task conflict, the rule wins:
> stop and ask.

## Core

Read this section at session start. Each line points to the section below that details it.

* Create a local branch, stage and commit freely outside `main`; ask before every other git write ([Authorization](#authorization)).
* Treat an authorization as one operation: it never covers the next one ([Authorization](#authorization)).
* As a child session, write on the one branch your prompt names, never on `main` ([Authorization](#authorization)).
* Run read-only commands freely: `status`, `log`, `diff`, `show`, `fetch` ([Authorization](#authorization)).
* Never push to a branch the user did not name ([Authorization](#authorization)).
* Author as the human of the working copy, never an agent, bot or model ([Authorship](#authorship)).
* End with the trailer `Assisted-by: <tool name>`, and never write `Co-Authored-by` ([Authorship](#authorship)).
* Rust touched: run `cargo fmt --all`, then clear every warning and every clippy warning ([Gates before a commit](#gates-before-a-commit)).
* `specs/` touched: run the seven spec gates ([Gates before a commit](#gates-before-a-commit)).
* `scripts/` touched: run `just test-scripts` and the gate the script holds ([Gates before a commit](#gates-before-a-commit)).
* Run `just prose` before every commit ([Gates before a commit](#gates-before-a-commit)).
* Mermaid block touched: render it locally before the commit ([Gates before a commit](#gates-before-a-commit)).
* Write an imperative subject of 72 characters maximum, with no final period ([Commit message](#commit-message)).
* Write a body that says why, in 1 000 characters maximum ([Commit message](#commit-message)).
* Write the subject as `<type>(<scope>): <imperative summary>` ([Commit message](#commit-message)).
* Land a child branch squashed, and a parent branch with `--no-ff` ([Landing on main](#landing-on-main)).
* Run `git config core.hooksPath .githooks` once per clone ([The commit hook](#the-commit-hook)).
* Before a commit, read `CONTRIBUTING.md` section 3 alone: the checks no gate holds.

## Authorization

* **Local work outside `main` is free.** `branch`, `checkout -b`, `add` and `commit` need no
  authorization on a branch other than `main`: each one is local and reversible.
* **Every other write needs an explicit authorization.** This covers `push`, `tag`, `push --force`,
  `rebase`, `reset --hard` and any write on `main`, a commit included. Each one reaches other people
  or can lose work.
* **An authorization covers one operation and never carries over.** An approved commit does not
  approve the next one. A push authorized once in a session does not authorize a second push.
* **Ask the user for it, expressly, every time.** One exception follows.
* **A child session holds a standing authorization on its own branch.** The prompt that creates
  it names one branch and grants the authorization for the whole session. The child creates that
  branch, commits on it and pushes it as often as the work needs, without asking again. It never
  writes to `main` or to any other branch. A message from its parent session relays the user's
  decisions, and the child applies it within its scope without asking the user again.
* **Read-only commands are free:** `status`, `log`, `diff`, `show`, `fetch`, `branch --list`.
* **Never push to a branch the user did not name.**

## Authorship

* **The author is the human who owns the working copy**, read from the configured `user.name` and
  `user.email`. Never an agent identity, a bot account or a model name.
* **`Co-Authored-by` is forbidden.** The last trailer names the tool that assisted, and the tool
  writes its own name: `Assisted-by: <tool name>`. **No rule of this repository names a vendor**, so
  a contributor picks the assistant they want and the repository stays portable between them.

## Gates before a commit

* **Pre-commit, mandatory when the commit touches Rust.** Run `cargo fmt --all`, then clear every
  compilation warning, then every `cargo clippy` warning. Commit only once the tree is clean.
  `./run_tests.sh lint` checks it.
* **A commit that touches `specs/`** runs seven more gates. The seven are `just contracts`,
  `just spec-code`, `just spec-refs`, `just spec-shape`, `just spec-answers`, `just index` and
  `just inventory`. No recipe runs them together, and the seven take under six seconds.
* **A commit that touches `scripts/`** runs `just test-scripts`, plus the gate that the script
  holds.
* **Every commit runs `just prose`**, whatever it touched: the gate reads Rust comments and
  Markdown alike. Every metric is a hard error, so the gate is green on the tree and a commit
  leaves it green.
* **A commit that adds or edits a ` ```mermaid ` block** renders every touched block locally first
  and commits only once each one parses. Use the mermaid CLI, for example
  `npx --yes @mermaid-js/mermaid-cli -i block.mmd -o /dev/null`. `just spec-code` checks the fence
  tag and not the diagram. A broken diagram passes the lint and fails only on the forge.

## Commit message

* **Commit message.** Imperative subject, 72 characters maximum, no final period. The body explains
  why, in 1 000 characters maximum, trailer excluded -- about four paragraphs. A body that needs
  more is a commit that does more than one thing: split it. Rest of the rules in
  `ai/ambre-writing-style.md`.
* **A commit that reaches `main` follows Conventional Commits.** The subject reads
  `<type>(<scope>): <imperative summary>`. The type is one of `feat`, `fix`, `perf`, `refactor`,
  `test`, `docs`, `ci`, `build` or `chore`. The scope names a crate or a spec area when one fits.
  The 72 characters count the prefix. A child session writes its own commits the same way.

## Landing on main

* **A child branch lands on `main` as one squashed commit.** Run `git merge --squash`, then commit
  with a subject that states the change, never the merge. A child branch is deleted once merged, so
  its name and its own commits tell a reader of `main` nothing. Write
  `feat(server): expose relay and SFU metrics`, not `Merge relay-metrics: ...`. Inside a child
  branch, `git merge origin/main` says what the merge resolved, or
  `chore: bring main into the branch` when it resolved nothing.
* **A parent session's branch lands on `main` with `git merge --no-ff`, when every commit on it
  stands alone.** Such a branch carries many unrelated changes, which a reader of `main` bisects
  and reverts one by one. Every commit on it follows Conventional Commits, its merges included,
  which read `chore: bring main into the branch` or say what they resolved. Land it after
  `git merge origin/main` and the full belt of `ai/ambre-story-workflow.md`: an agent branch runs
  no CI, and `main` runs it. The merge commit takes a Conventional subject that states what the
  branch brings, so `git log --first-parent main` reads as it would after a squash. A branch with a
  commit that does not stand alone is squashed instead.

## The commit hook

* **A hook holds the two rules that carry a number**, because an author estimates a character count
  instead of measuring it. It holds the type prefix too, a closed list. Turn it on once per clone
  -- git never ships a hook inside a clone, so this is an adoption, not an imposition:

  ```bash
  git config core.hooksPath .githooks
  ```

  It refuses a subject over 72 characters, a subject ending on a period, and a body over 1 000
  characters. It also refuses a `Co-Authored-by` trailer and a character outside printable ASCII.
  `scripts/commit_msg.py` holds the rules and the reason for each, and runs standalone on any
  message file. It checks shape and never vocabulary: no rule of it names a person or a tool.
  Whether the subject is imperative stays a review rule.
