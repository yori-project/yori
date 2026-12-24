# The app's documentation

These docs are the source of truth for what Yori's desktop app is and how
it is built. Agents working on it read them before writing code and update
them in the same change when behaviour changes.

## Reading order

| Doc | Read it when |
|---|---|
| [stage-gates.md](stage-gates.md) | Always: no stage is built until the owner has grilled and locked its gate in [gates/](gates/README.md) |
| [private-panel.md](private-panel.md) | Private Mac panels, isolation requirements and panel API 4 |
| [designs/](designs/README.md) | Before building a task: its design, written and reviewed first ([designs/TEMPLATE.md](designs/TEMPLATE.md)) |
| [product.md](product.md) | Always first: what Yori is, the vocabulary, what's in and out of scope |
| [app-requirements.md](app-requirements.md) | Always: the owner's requirements (the numbers client.md cites) and the UX rules |
| [architecture.md](architecture.md) | Before touching more than one crate, or adding one |
| [worktree-cleanup.md](worktree-cleanup.md) | Selecting and cleaning up worktrees together |
| [client.md](client.md) | The app itself: UI, keys, rendering, presence, the automation socket |
| [languages.md](languages.md) | Changing the app's words or adding a language: the guide for whoever translates |
| [app-agents.md](app-agents.md) | The agent catalog, and what people see of their agents in the app |
| [open-questions.md](open-questions.md) | Preparing a gate: the app's unanswered questions |
| [roadmap.md](roadmap.md) | Picking up work: what the app still has to build |
| [decisions.md](decisions.md) | Why a technology or rule was chosen; add an entry when you make a lasting choice |
| [PRIVACY.md](PRIVACY.md) | Changing what the app sends in its usage reports: what people are told of them |
| [engineering/standards.md](engineering/standards.md) | Always, before writing code |
| [engineering/testing.md](engineering/testing.md) | Always, before writing tests |
| [engineering/app-testing.md](engineering/app-testing.md) | Testing the app: its layers of tests, its smoke checks and its people in scenarios, and where and how they run |
| [engineering/scenarios.md](engineering/scenarios.md) | Validating your own work end to end: the app's end of the harness and its catalog |
| [engineering/input-matrix.md](engineering/input-matrix.md) | A pull request touches keys, layouts or input methods: the manual cases per platform |
| [engineering/releases.md](engineering/releases.md) | Making or checking a release: the app's file and the signing of each release |
| [agents/](agents/issue-tracker.md) | Agents: the issue tracker, its triage labels, and where the glossary and decisions are |

## Status words

Until a locked gate confirms them, all docs are proposals.

Each doc starts with a status line:

- **Draft**: direction agreed, details may change.
- **Agreed**: build to it; changes need a decision entry.
- **Built**: describes shipped behaviour; keep it true.
