# How developers structure work with coding agents (December 2026)

Research for Julka's default workflow. Written 2026-12-11. Practices change every few months, so every claim carries a link and, where known, a date.

## Summary

1. Almost every method converges on the same spine: **align → plan → build with a check → independent review → human merge**. The methods differ mostly in how much written ceremony sits before the build.
2. Heavy spec-driven development (SDD) tools (Spec-Kit, Kiro, BMAD, GSD, Tessl) peaked in late 2025. Practitioners now report spec fatigue: too much Markdown to review, one process for every task size, and agents that still drift from the spec.
3. What survives is light: a short interview ("grill me") that ends in a short spec, a read-only plan step, and tickets only when work spans several sessions.
4. Every tool that kept users added a **fast lane** (Kiro Quick Spec, BMAD Fast Lane, Pocock's "skip the spec if it fits one context window").
5. The strongest consensus is the **check**: the agent needs something that returns pass/fail (tests, build, linter, screenshot). TDD helps, but agents tend to skip it unless something enforces it.
6. **Review is the bottleneck** everywhere. Agents produce more than humans can read. Reviews get shallow, and teams move to smaller units, fresh-context AI review against the spec, and evidence such as test output, screenshots and demos.
7. Parallel agents work for research, maintenance and well-specified tickets. Most practitioners report a ceiling of about 1–4 concurrent agents because the human context-switching cost dominates.
8. Orchestration tools are seen as too complex or fragile: Gas Town drew strong criticism, Vibe Kanban announced it is sunsetting, and GSD's original repo was archived. Users ask for one simple thing: a status view that shows which agent needs me.
9. Proposed Julka default: **Idea → Spec (optional) → Tickets (optional) → Build → Review → Done**, with a plan gate inside Build and a hard rule of one ticket = one worktree = one agent.
10. Human gates by default: approve the spec, approve the ticket list, answer agent questions, approve the review, merge. Everything else is automatic.

---

## 1. Named methods and tools

### Comparison table

| Method / tool | Stages | Artifacts | Human approves | Unit of work |
|---|---|---|---|---|
| GitHub Spec-Kit | constitution → specify → plan → tasks → implement → converge | Markdown under `.specify/` | After each command ("reviewing each result before continuing") | One feature |
| Amazon Kiro specs | requirements (or design first) → design → tasks → run tasks | `requirements.md` / `bugfix.md`, `design.md`, `tasks.md` in `.kiro/specs/` | Between phases (Quick Spec skips the gates) | One feature; tasks run in dependency waves |
| BMAD Method v7 | Fast Lane, or Full Depth: clarify → plan/design → slice → build/verify | Briefs, specs, architecture, UX docs, ticket tree | Explicit decisions, gates not formally named | Self-sizing by task |
| GSD (Get Shit Done, now GSD Core) | new-project → per phase: discuss → plan → execute → verify → ship | `STATE.md`, `CONTEXT.md`, phase plans | Discuss and verify steps | A "phase"; each plan must fit a fresh context |
| Tessl | Spec-as-source; registry of library specs | Specs mapped 1:1 to code files | Spec edits | One file/module |
| Matt Pocock skills | grill-with-docs → to-spec → to-tickets → implement (TDD) → code-review → (PR) → retro | `GLOSSARY.md`, ADRs, spec issue, tickets with blocking edges | Grill answers, ticket quiz, review findings, PR | One ticket = one fresh context window; vertical slice |
| Anthropic / Claude Code | (interview → SPEC.md) → plan mode → implement with a check → fresh reviewer → PR | `SPEC.md`, plan file, PR | Plan approval, final merge | One session per task; `/batch` splits into 5–30 units |
| OpenAI Codex | (plan mode or PLANS.md) → implement → tests/checks → `/review` → PR | `AGENTS.md`, `PLANS.md` ExecPlan, `code_review.md` | Plan, accept diff | One chat per coherent unit; ExecPlans for multi-hour work |
| GitHub Copilot cloud/coding agent | assign issue → research/plan → implement → draft PR → comment to iterate | Branch, PR, session logs | PR review; agent cannot approve or merge | One issue = one branch = one PR |
| Google Jules | task → plan → approve plan → code → review | Plan, diff | Plan approval (auto-approves on a timer) | One task |

### GitHub Spec-Kit

- Spec-Kit treats specifications as "executable" primary artifacts and runs as slash commands inside the agent ([GitHub Spec Kit site](https://github.github.com/spec-kit/); [GitHub blog, Sept 2025](https://github.blog/ai-and-ml/github-copilot/spec-driven-development-with-ai-get-started-with-a-new-open-source-toolkit/)).
- The current README lists `/speckit-constitution`, `/speckit-specify`, `/speckit-plan`, `/speckit-tasks`, `/speckit-implement` and a new `/speckit-converge` loop that you repeat until it reports converged. Extensions add bug-fix and idea-assessment flows (go / needs-clarification / kill) ([github/spec-kit README](https://github.com/github/spec-kit), read Dec 2026).
- The human reviews each result before running the next command ([github/spec-kit README](https://github.com/github/spec-kit)).

### Amazon Kiro specs

- Three files per feature: `requirements.md` (user stories and acceptance criteria, EARS "WHEN … THE SYSTEM SHALL" notation), `design.md`, `tasks.md`. Bugfix specs replace requirements with `bugfix.md` (current, expected, unchanged behaviour) ([Kiro specs docs, updated 2026-11-15](https://kiro.dev/docs/specs/)).
- "Run all tasks" builds a dependency graph and runs tasks in waves; tasks inside a wave run concurrently ([Kiro specs docs](https://kiro.dev/docs/specs/)).
- **Quick Spec** generates all three documents in one pass with no approval gates, for well-understood features ([Kiro specs docs](https://kiro.dev/docs/specs/)). This is Kiro's fast lane.

### BMAD Method

- v7 is current. A "Chief of Staff" agent routes work to named specialists. Small changes take the **Fast Lane** directly to the builder agent; complex work takes **Full Depth** (clarify → plan/design → slice into a ticket tree → build and verify) ([BMAD-METHOD README](https://github.com/bmad-code-org/BMAD-METHOD), read Dec 2026).
- The process "sizes itself to the work" ([BMAD-METHOD README](https://github.com/bmad-code-org/BMAD-METHOD)). Earlier versions were criticised for one heavy process; v7 moved to adaptive depth.

### GSD (Get Shit Done)

- Built for Claude Code to fight "context rot". The loop per phase is discuss → plan → execute → verify → ship. Plans must fit a fresh context window, and executors run in parallel waves, each in a clean subagent context ([GSD Core README](https://github.com/open-gsd/gsd-core)).
- The original repo was archived on 2026-06-26 and moved to a community-maintained GSD Core ([gsd-build/get-shit-done](https://github.com/gsd-build/get-shit-done)). Matt Pocock names GSD, BMAD and Spec-Kit as frameworks that "own the process" and take control away from the developer (local copy of his README, see below).

### Tessl

- Tessl aims at **spec-as-source**: the spec, not the code, is the maintained artifact, with specs mapped to code files. It also runs a registry of library specs to stop API hallucinations ([Tessl launch post, Sept 2025](https://tessl.io/blog/tessl-launches-spec-driven-framework-and-registry/); [Thoughtworks Radar: SDD](https://www.thoughtworks.com/radar/techniques/spec-driven-development)).
- Böckeler (Oct 2025) found Tessl the only tool that really tries spec-anchored or spec-as-source; the others are spec-first only ([martinfowler.com, 2025-10-15](https://www.martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html)). Secondary coverage in 2026 says no tool really delivers spec-as-source yet ([InfoWorld, secondary](https://infoworld.com/article/4171332/four-cutting-edge-tools-for-spec-driven-development.html)).

### Matt Pocock's skills (v1.3.1, installed locally)

Source: local install `mattpocock-skills 1.3.1` (README and `docs/engineering/*.md`), upstream [github.com/mattpocock/skills](https://github.com/mattpocock/skills).

- **Flow:** `grill-with-docs → to-spec → to-tickets → implement → code-review → retro` (`docs/engineering/implement.md`). `pr` shapes the PR body.
- **Grill:** the agent interviews you until every branch of the design is resolved, and updates `GLOSSARY.md` and ADRs. He calls misalignment the most common failure (README).
- **Spec is optional:** `to-spec` exists only when the build is too big for one session. If the work fits one context window, go straight to `implement` (`docs/engineering/to-spec.md`). The spec is a **decision record**, not a place to make new decisions.
- **Tickets:** each ticket is a vertical "tracer bullet" slice that you can demo alone, sized for one fresh context window, with explicit blocking edges. The known failure is over-decomposition, so the user is quizzed on the ticket list; a useful check is "what can I demo when this is done?" (`docs/engineering/to-tickets.md`).
- **Implement:** never reopens the plan; drives TDD at agreed seams; runs `code-review`; commits. One ticket per session, clear context between tickets. It commits directly and does not open a PR, which several users find too eager (`docs/engineering/implement.md`).
- **Parallel:** `implement-spec` runs the ready frontier of the ticket graph in parallel subagents, each in its own worktree, merging into one integration branch. Running several sessions in one checkout corrupted commits and stashes in a field report (`docs/engineering/implement-spec.md`, `implement.md`).
- **Review:** two separate subagents check **Standards** (repo conventions) and **Spec** (does it do what the ticket asked); the verdicts are never blended (`docs/engineering/code-review.md`).
- **Triage labels:** `needs-triage`, `needs-info`, `ready-for-agent` (AFK: an agent can do it unattended), `ready-for-human`, `wontfix` (`docs/agents/triage-labels.md`).

### Anthropic guidance (Claude Code)

- The original April 2025 post named "explore, plan, code, commit" and "write tests, commit; code, iterate, commit" as the core workflows. That URL now redirects to the current docs page ([anthropic.com/engineering/claude-code-best-practices](https://www.anthropic.com/engineering/claude-code-best-practices) → [code.claude.com best practices](https://code.claude.com/docs/en/best-practices)).
- The current page (read Dec 2026) is organised around failure causes, not phases: the agent lacks information, the agent has **no check to run**, a rule needs enforcement (hooks), or a default is wrong ([best practices](https://code.claude.com/docs/en/best-practices)).
- When you do not know what you want, ask Claude to interview you and write `SPEC.md`, then **start a fresh session** to build from it ([best practices](https://code.claude.com/docs/en/best-practices)).
- Plan mode is read-only exploration; the human approves, edits (Ctrl+G) or keeps planning; plans live in `~/.claude/plans/` ([permission modes docs](https://code.claude.com/docs/en/permission-modes)). The cloud "Ultraplan" preview was removed ([Ultraplan page](https://code.claude.com/docs/en/ultraplan)).
- Review with a subagent **that did not write the code**, against the spec, and tell it to skip style, because a reviewer asked to find problems always finds something ([best practices](https://code.claude.com/docs/en/best-practices)).
- Unattended runs need five answers: what "done" means, how it checks itself, what it may touch (worktree, branch), what stops it, and who signs off ([best practices](https://code.claude.com/docs/en/best-practices)).
- The "What you can stop doing" table drops older advice: aggressive context management, subagents for better answers, "think harder" prompts ([best practices](https://code.claude.com/docs/en/best-practices)).
- Parallel work: one worktree per session (`claude -w`), `.worktreeinclude` for gitignored files, `/batch` to split a mechanical change into 5–30 units with one PR each ([best practices](https://code.claude.com/docs/en/best-practices)).
- Claude Code **projects** (beta, 2026-09-17): a coordinator chat delegates to parallel cloud threads, each on its own branch, and assembles the result ([Anthropic, projects redesigned](https://claude.com/resources/articles/projects-redesigned)). HN users asked for at-a-glance status ("needs you / working / done"), per-worker diffs with test results, local execution, and token pacing ([HN discussion](https://news.ycombinator.com/item?id=50492141)).

### OpenAI Codex guidance

- Every prompt states Goal, Context, Constraints and "Done when". Plan first for hard tasks with plan mode, an interview, or a `PLANS.md` template ([Codex best practices](https://learn.chatgpt.com/guides/best-practices)).
- The ExecPlan (`PLANS.md`) pattern let Codex work for more than seven hours from one prompt ([OpenAI cookbook, Oct 2025](https://developers.openai.com/cookbook/articles/codex_exec_plans)).
- Codex writes tests, runs checks and reviews its own diff before you accept; `/review` compares against a base branch; Codex can review GitHub PRs ([Codex best practices](https://learn.chatgpt.com/guides/best-practices)).
- One chat per coherent unit of work; never run live tasks on the same files without worktrees ([Codex best practices](https://learn.chatgpt.com/guides/best-practices)).

### Issue-to-PR agents

- **GitHub Copilot coding agent:** assign an issue; it opens a draft PR; you iterate by commenting `@copilot` on the PR; it cannot approve or merge its own PR ([GitHub docs: work on an issue](https://docs.github.com/en/copilot/using-github-copilot/coding-agent/using-copilot-to-work-on-an-issue)). The newer "Copilot in the cloud" adds a research/plan step that you can refine before a PR is created; one branch and one PR per task; 59-minute limit on Actions-based sessions ([GitHub docs: about the coding agent](https://docs.github.com/copilot/concepts/coding-agent/about-copilot-coding-agent)).
- **GitHub mission control** (Agent HQ, Oct 2025): one view to assign, steer and review many agents ([GitHub blog, Agent HQ](https://github.blog/news-insights/product-news/welcome-home-agents/)). Its guide recommends parallel runs only for independent tasks, early intervention from session logs, and lists red flags: files changed outside scope, unrequested refactors, repeated failing approaches ([GitHub blog, 2025-12-01](https://blog.github.com/ai-and-ml/github-copilot/how-to-orchestrate-agents-using-mission-control/)).
- **Google Jules:** presents a plan after setting up a VM; you give feedback or approve; it **auto-approves on a timer** if you leave ([Jules docs: review plan](https://jules.google/docs/review-plan/)).

### Board-style orchestrators (Julka's direct neighbours)

- **Vibe Kanban:** kanban issues → workspace (branch, terminal, dev server, worktree) → review diff with inline comments sent to the agent → PR → merge. Its README now says the project is sunsetting ([vibe-kanban README](https://raw.githubusercontent.com/BloopAI/vibe-kanban/main/README.md), read Dec 2026; no date or reason given there).
- **Conductor:** Mac app, parallel Claude Code/Codex in worktrees, per-workspace diff review, PR, merge, archive ([Conductor docs](https://www.conductor.build/docs)). The Claude desktop app now ships parallel sessions with diff review and PR monitoring ([Conductor guide, vendor](https://www.conductor.build/workflows/run-parallel-claude-codes)).
- **Gas Town (Steve Yegge):** a many-agent orchestrator criticised for an "overwhelming" number of ad hoc concepts ([Maggie Appleton, secondary](https://maggieappleton.com/gastown); [Steve Klabnik](https://steveklabnik.com/writing/how-to-think-about-gas-town/)). Simon Willison reported it later broke down after a model behaviour problem ([Willison, 2026-08-04](https://simonwillison.net/2026/Aug/4/steve-yegge/)).

---

## 2. Practitioner evidence

**Access note:** Reddit blocks the research tools used here. Reddit evidence below comes from a CMU study that coded 31,079 Reddit threads plus 7,630 web articles ([Agarwal et al., arXiv 2607.07980, 2026-07-08](https://arxiv.org/html/2607.07980v1)). Hacker News threads were read directly.

### What works

- **Interview before building.** Anthropic, Codex, Pocock and Osmani all recommend the agent asks you questions and writes a short spec ([Claude best practices](https://code.claude.com/docs/en/best-practices); [Codex best practices](https://learn.chatgpt.com/guides/best-practices); [Osmani, 2026-01-04](https://addyosmani.com/blog/ai-coding-workflow/)). Osmani calls the result a "waterfall in 15 minutes".
- **Separate planning sessions from execution sessions**, and split large work into clear, separate tasks (Mitchell Hashimoto, [My AI Adoption Journey, 2026-02-05](https://mitchellh.com/writing/my-ai-adoption-journey)).
- **Plan files are enough for many.** In "Ask HN: What happened to SDD?" (~Aug 2026) commenters say current models need only a plan file with requirements and verification steps, plus validation loops ([HN 49182353](https://news.ycombinator.com/item?id=49182353)).
- **Give the agent a check.** Tests, build, lint, screenshot ([Claude best practices](https://code.claude.com/docs/en/best-practices)); Hashimoto's "harness engineering" adds a permanent fix to `AGENTS.md` or a script each time the agent makes a mistake ([Hashimoto](https://mitchellh.com/writing/my-ai-adoption-journey)). The Ralph loop takes this to the extreme: a loop that reruns the agent against pinned specs until tests pass, one item per loop, fresh context each time ([codecentric, secondary](https://codecentric.de/en/knowledge-hub/blog/the-ralph-wiggum-loop-autonomous-code-generation-with-a-fresh-context)).
- **Small units.** DORA 2025 lists small batches as one of seven capabilities that amplify AI's positive effect, because AI makes large, hard-to-review changes easy ([Google Cloud, DORA AI Capabilities Model](https://cloud.google.com/blog/products/ai-machine-learning/introducing-doras-inaugural-ai-capabilities-model)). Osmani commits after each focused task as a save point ([Osmani](https://addyosmani.com/blog/ai-coding-workflow/)).
- **Fresh context per task.** Clear between tasks ([Claude best practices](https://code.claude.com/docs/en/best-practices)); one chat per unit ([Codex](https://learn.chatgpt.com/guides/best-practices)); one ticket per fresh window (Pocock `implement.md`); GSD and Ralph build on the same idea.
- **Worktrees for isolation** when running more than one agent ([Claude best practices](https://code.claude.com/docs/en/best-practices); [Codex](https://learn.chatgpt.com/guides/best-practices)). Simon Willison uses fresh checkouts in `/tmp` instead ([Willison, 2025-10-05](https://simonwillison.net/2025/Oct/5/parallel-coding-agents/)).
- **TDD, with enforcement.** Kent Beck drives the agent through a `plan.md` list of tests, one test per "go" ([Beck, Augmented Coding](https://tidyfirst.substack.com/p/augmented-coding-beyond-the-vibes)); Willison's guide has a red/green TDD chapter ([Agentic Engineering Patterns](https://simonwillison.net/guides/agentic-engineering-patterns/linear-walkthroughs/)). Beck and his readers report the agent often skips TDD unless held to it. In a Nov 2026 HN thread, some argue agent-written TDD yields bulky low-signal tests and prefer risk-based testing ([HN 50727922](https://news.ycombinator.com/item?id=50727922)).
- **Cross-model review.** Several HN users plan with Claude and review with Codex, or the reverse; fresh reviewers keep finding real bugs for two or three rounds ([HN 50366117](https://news.ycombinator.com/item?id=50366117); [HN 50727922](https://news.ycombinator.com/item?id=50727922)).

### Parallel agents: limited, not zero

- Willison runs parallel agents mostly for research, low-stakes maintenance and precisely specified work, because review is the "natural bottleneck" ([Willison, 2025-10-05](https://simonwillison.net/2025/Oct/5/parallel-coding-agents/)).
- Hashimoto deliberately runs **one** background agent, turns its notifications off, and reviews at natural breaks. End-of-day agents do research and triage in parallel ([Hashimoto](https://mitchellh.com/writing/my-ai-adoption-journey)).
- Osmani: "supervision scales, understanding doesn't"; his ceiling is three or four threads, each scoped to about 30 minutes of review ([Osmani, 2026-04-07](https://addyosmani.com/blog/cognitive-parallel-agents/)). In his workflow post he usually keeps one main agent and one reviewer ([Osmani, 2026-01-04](https://addyosmani.com/blog/ai-coding-workflow/)).
- In "Ask HN: What's your current AI agentic setup?" (~Nov 2026, 700+ comments), people report 2–3 concurrent tasks before fatigue; a few heavy users run custom dispatchers; several question whether orchestration pays off on small projects ([HN 50366117](https://news.ycombinator.com/item?id=50366117)).
- "Broken rhythm" thread: short waits break flow. Coping: go async with clear success criteria, batch reviews, use the wait to write the next spec ([HN 47356614](https://news.ycombinator.com/item?id=47356614)).

### What fails or was abandoned

- **Heavy SDD.** Böckeler: Kiro turned a small bug into 4 user stories with 16 acceptance criteria; Spec-Kit produced verbose, repetitive Markdown; agents still ignored parts of the spec; the templates gave a false sense of control. Her line: "I'd rather review code than all these markdown files" ([martinfowler.com, 2025-10-15](https://www.martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html)).
- "SDD: The Waterfall Strikes Back" (Nov 2025): rigid specs drift from code; one Spec-Kit run built a large codebase on a wrong reading of the spec; the author says plan mode already covers the useful part ([HN 45935763](https://news.ycombinator.com/item?id=45935763)).
- "The bitter lesson ate your AI factory" (Oct 2026) argues stronger models make heavy scaffolding unnecessary; commenters still defend specs as shared understanding and insist on review ([HN 50727922](https://news.ycombinator.com/item?id=50727922)).
- **Over-decomposition.** The most reported problem with Pocock's `to-tickets`: too many atomic tickets (`docs/engineering/to-tickets.md`).
- **Complex orchestrators.** Gas Town criticism (above); harness churn across OpenCode, Pi, OpenClaw and others, with users returning to the official CLI or desktop app ([HN 50366117](https://news.ycombinator.com/item?id=50366117)). Vibe Kanban sunsetting and the GSD repo archive show how fast this layer churns.
- **Compounding errors at speed.** Mario Zechner argues agents accumulate mistakes faster than humans and recommends capping generation to what you can review; Willison agrees about "cognitive debt" ([Willison link post, 2026-03-25](https://simonwillison.net/2026/Mar/25/thoughts-on-slowing-the-fuck-down/)).
- **Opaque multi-agent coordinators.** Users of Claude Code projects cannot see which thread is stuck and want a triage-style list of pending decisions ([HN 50492141](https://news.ycombinator.com/item?id=50492141)).
- **Sharing one checkout between sessions** corrupts git state (Pocock `implement.md` field report).

---

## 3. The review bottleneck

### What the evidence says

- Agents produce code faster than people review it. Common reactions are skimming and rubber-stamping. Polished AI code lowers the reviewer's guard. Missing design intent makes review slower ([Agarwal et al., 2026](https://arxiv.org/html/2607.07980v1)).
- The share of merged agent PRs with no human review fell from over 50% (mid-2025) to about 12–13% (early 2026), close to the human baseline; the authors warn that some trends reverse under other analysis choices ([Agarwal et al.](https://arxiv.org/html/2607.07980v1)).
- Practices that help: risk-tiered review (gate only material changes), clear human accountability, gates for sensitive code ([Agarwal et al.](https://arxiv.org/html/2607.07980v1)).
- Automated review catches real defects but also false positives; tell the reviewer to skip style ([Claude best practices](https://code.claude.com/docs/en/best-practices)) and expect diminishing returns ([HN 50366117](https://news.ycombinator.com/item?id=50366117)).

### Techniques teams use

1. **Shrink the unit.** One ticket = one reviewable diff, about 30 minutes of review ([Osmani](https://addyosmani.com/blog/cognitive-parallel-agents/); [DORA](https://cloud.google.com/blog/products/ai-machine-learning/introducing-doras-inaugural-ai-capabilities-model)).
2. **Review the plan, not only the code.** A wrong plan is cheaper to catch than a wrong diff ([Jules](https://jules.google/docs/review-plan/); [Claude plan mode](https://code.claude.com/docs/en/permission-modes); [Copilot cloud](https://docs.github.com/copilot/concepts/coding-agent/about-copilot-coding-agent)).
3. **Fresh-context AI review first, against the spec**, two axes (standards / spec) kept separate (Pocock `code-review.md`; [Claude best practices](https://code.claude.com/docs/en/best-practices)), ideally a different model family ([HN 50727922](https://news.ycombinator.com/item?id=50727922)).
4. **Demand evidence**: the command and its output, screenshots, a demo document. "All tests pass" alone tells you little ([Claude best practices](https://code.claude.com/docs/en/best-practices)). Willison's Showboat makes the agent build a Markdown demo with real command output ([Willison, 2026-02-10](https://simonwillison.net/2026/feb/10/showboat-and-rodney/)).
5. **Read the session log for misread intent**, and check files changed outside scope ([GitHub mission control guide](https://blog.github.com/ai-and-ml/github-copilot/how-to-orchestrate-agents-using-mission-control/)).
6. **Linear walkthroughs**: ask a fresh agent to explain the change in order, with snippets pulled by commands, not retyped ([Willison guide](https://simonwillison.net/guides/agentic-engineering-patterns/linear-walkthroughs/)).
7. **Batch reviews** instead of reacting to each notification ([Hashimoto](https://mitchellh.com/writing/my-ai-adoption-journey); [HN 47356614](https://news.ycombinator.com/item?id=47356614)).

### UI support that helps (implications for Julka)

- A **"needs you" queue** sorted by what blocks progress: questions, plan approvals, reviews ([HN 50492141](https://news.ycombinator.com/item?id=50492141)).
- **Per-ticket diff with inline comments that go back to the agent** (Vibe Kanban and Conductor both converged on this: [Vibe Kanban](https://raw.githubusercontent.com/BloopAI/vibe-kanban/main/README.md); [Conductor](https://www.conductor.build/docs)).
- **Review card layout**: spec/acceptance criteria as a checklist next to the diff, AI review findings per axis, check evidence (test output, screenshots), files-outside-scope warning.
- **Scope signal**: diff size and touched paths compared with the ticket, flagged before the human opens it.

---

## 4. Proposed default workflow for Julka

Design rules drawn from the evidence:

- Two lanes, one board: a **fast lane** (ticket straight to build) and a **full lane** (idea → spec → tickets). Every surviving method has both.
- **One ticket = one worktree = one agent session = one diff.** Fresh context per ticket.
- **The check is part of the ticket.** No ticket enters Build without a "done when" that a machine can verify.
- Keep artifacts short and few. Julka stores them; the human sees summaries and checklists, not walls of Markdown.
- Status ("needs you", "working", "done", "error") is an overlay on cards, not extra columns.

### Stages

| # | Stage | Enters | Leaves | Who moves it on | Optional? |
|---|---|---|---|---|---|
| 1 | **Idea** | A one-line need (typed, or later from Redmine/GitHub) | Same, triaged: fast lane or full lane | Human | No (it is the inbox) |
| 2 | **Spec** | An idea in the full lane | Short spec: goal, decisions, out of scope, acceptance criteria, how to check. Agent interviews the human ("grill"). | Human approves the spec | Yes; skip when the work fits one session |
| 3 | **Tickets** | Approved spec | 1..n tickets: vertical slice, "done when" check, "demo path", blocking edges | Human approves the list (merge/split) | Yes; skip when one ticket is enough |
| 4 | **Build** | A ready ticket with no open blockers | Commits on the ticket branch, check passing, evidence attached, agent checklist ticked | Automatic. Internal steps: plan (read-only) → optional **plan gate** → implement with the check (TDD where configured) → self-check | No |
| 5 | **Review** | Build finished with a passing check | Approved diff, or comments sent back to Build | Automatic AI review (fresh context, other provider if available, axes: spec and standards), then **human** approves or returns | No |
| 6 | **Done** | Approved diff | Merged branch (local rebase or PR + green CI); worktree cleaned up | Human merges (auto-merge when green: opt-in) | No |

Reopen path: a Done ticket can return to **Build** with a new comment. Julka keeps the spec and ticket history, and starts a fresh agent session on a new branch from `main`.

### Transitions

- **Automatic:** Tickets → Build when blockers close (only if auto-start is on, within a concurrency limit); plan → implement when the plan gate is off; Build → Review when the check passes; AI review → human review.
- **Human:** Idea → lane choice; Spec approval; ticket list approval; plan approval (when the gate is on); answers to agent questions at any time; Review approve/return; merge.
- **Alerts (from AGENTS.md product list):** agent waiting for input, plan waiting for approval, Build done (ready for review), check failing after N attempts, quota almost exhausted.

### Suggested defaults (smallest useful version)

- Fast lane by default; full lane is one click on the Idea card.
- Plan gate on for full-lane tickets, off for fast-lane tickets.
- Concurrency limit: 2 running agents per developer (evidence points at 1–4).
- AI review always on before human review; skip style findings.
- Merge: human click. No auto-merge in v1.

### Open questions for the developers

1. **Where do specs and tickets live?** Julka's database, Markdown files in the repo (spec-anchored, reviewable in PRs), or the tracker (GitHub issues later)?
2. **Spec-first or spec-anchored?** Throw the spec away after Done, or keep it updated as living documentation?
3. **Plan gate default:** on, off, or Jules-style auto-approve after a timeout?
4. **Auto-start:** should ready tickets start by themselves when blockers close, or always wait for a click? What concurrency limit, and is it per developer, per account or per quota?
5. **Check enforcement:** require TDD, or only "a command that returns pass/fail"? Enforced by Julka (e.g. a Stop hook) or by prompt?
6. **AI reviewer:** same provider as the builder, or a different one by default (Julka already supports several)?
7. **Merge path:** local rebase onto `main`, or always PR + CI? What does "Done" mean for projects without CI?
8. **Reopen semantics:** reopen the same card, or create a linked follow-up ticket?
9. **Prompts:** reuse existing skills (Pocock, Spec-Kit) as the agent instructions per stage, or ship Julka's own small prompts? How does a developer customise a stage?
10. **Agent lifetime:** do agents keep running after the app closes (already open in AGENTS.md)? This decides whether unattended runs need caps (turns, spend) from day one.
11. **Notifications:** push every event, or batch them so the developer reviews at natural breaks?

---

## Sources

Primary sources (method owners, docs, original threads and posts):

- Anthropic, Claude Code best practices (read 2026-12): https://code.claude.com/docs/en/best-practices
- Anthropic, original best-practices post (now redirects): https://www.anthropic.com/engineering/claude-code-best-practices
- Anthropic, permission modes / plan mode: https://code.claude.com/docs/en/permission-modes
- Anthropic, Ultraplan removal notice: https://code.claude.com/docs/en/ultraplan
- Anthropic, Claude Code projects redesigned (2026-09-17): https://claude.com/resources/articles/projects-redesigned
- OpenAI, Codex best practices: https://learn.chatgpt.com/guides/best-practices
- OpenAI cookbook, Using PLANS.md (Oct 2025): https://developers.openai.com/cookbook/articles/codex_exec_plans
- GitHub, Spec-Kit README: https://github.com/github/spec-kit
- GitHub, Spec Kit site: https://github.github.com/spec-kit/
- GitHub blog, Spec-Kit launch (Sept 2025): https://github.blog/ai-and-ml/github-copilot/spec-driven-development-with-ai-get-started-with-a-new-open-source-toolkit/
- GitHub docs, Copilot coding agent on an issue: https://docs.github.com/en/copilot/using-github-copilot/coding-agent/using-copilot-to-work-on-an-issue
- GitHub docs, about Copilot coding agent: https://docs.github.com/copilot/concepts/coding-agent/about-copilot-coding-agent
- GitHub blog, Agent HQ (Oct 2025): https://github.blog/news-insights/product-news/welcome-home-agents/
- GitHub blog, mission control guide (2025-12-01): https://blog.github.com/ai-and-ml/github-copilot/how-to-orchestrate-agents-using-mission-control/
- Google, Jules plan review docs: https://jules.google/docs/review-plan/
- Kiro, specs docs (updated 2026-11-15): https://kiro.dev/docs/specs/
- BMAD-METHOD README (v7): https://github.com/bmad-code-org/BMAD-METHOD
- GSD original repo (archived 2026-06-26): https://github.com/gsd-build/get-shit-done
- GSD Core README: https://github.com/open-gsd/gsd-core
- Tessl launch post: https://tessl.io/blog/tessl-launches-spec-driven-framework-and-registry/
- Matt Pocock skills (upstream): https://github.com/mattpocock/skills
- Matt Pocock skills v1.3.1, local copy: `mattpocock-skills 1.3.1/README.md` and `docs\engineering\{to-spec,to-tickets,implement,implement-spec,code-review,ask-matt}.md`, `docs\agents\triage-labels.md`
- Vibe Kanban README: https://raw.githubusercontent.com/BloopAI/vibe-kanban/main/README.md
- Conductor docs: https://www.conductor.build/docs
- Conductor parallel Claude Code guide (vendor): https://www.conductor.build/workflows/run-parallel-claude-codes

Practitioner posts and threads:

- Birgitta Böckeler, Understanding SDD: Kiro, spec-kit, Tessl (2025-10-15): https://www.martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html
- HN, SDD: The Waterfall Strikes Back (2025-11-15): https://news.ycombinator.com/item?id=45935763
- HN, Ask HN: What happened to SDD? (~2026-08): https://news.ycombinator.com/item?id=49182353
- HN, The bitter lesson ate your AI factory (~2026-11): https://news.ycombinator.com/item?id=50727922
- HN, Ask HN: What's your current AI agentic setup? (~2026-11): https://news.ycombinator.com/item?id=50366117
- HN, Ask HN: broken rhythm of agentic coding (~2026-03): https://news.ycombinator.com/item?id=47356614
- HN, Claude Code projects parallel workers (~2026-11): https://news.ycombinator.com/item?id=50492141
- Mitchell Hashimoto, My AI Adoption Journey (2026-02-05): https://mitchellh.com/writing/my-ai-adoption-journey
- Simon Willison, Embracing the parallel coding agent lifestyle (2025-10-05): https://simonwillison.net/2025/Oct/5/parallel-coding-agents/
- Simon Willison, Showboat and Rodney (2026-02-10): https://simonwillison.net/2026/feb/10/showboat-and-rodney/
- Simon Willison, Agentic Engineering Patterns, linear walkthroughs: https://simonwillison.net/guides/agentic-engineering-patterns/linear-walkthroughs/
- Simon Willison on Mario Zechner, slowing down (2026-03-25): https://simonwillison.net/2026/Mar/25/thoughts-on-slowing-the-fuck-down/
- Simon Willison on Steve Yegge / Gas Town (2026-08-04): https://simonwillison.net/2026/Aug/4/steve-yegge/
- Addy Osmani, My LLM coding workflow going into 2026 (2026-01-04): https://addyosmani.com/blog/ai-coding-workflow/
- Addy Osmani, Your parallel agent limit (2026-04-07): https://addyosmani.com/blog/cognitive-parallel-agents/
- Kent Beck, Augmented Coding: Beyond the Vibes: https://tidyfirst.substack.com/p/augmented-coding-beyond-the-vibes
- Steve Klabnik, How to think about Gas Town: https://steveklabnik.com/writing/how-to-think-about-gas-town/

Research and secondary write-ups (marked secondary in the text):

- Agarwal, Miller, Kästner, Vasilescu, 3100 Opinions on Code Review in an AI World (arXiv, 2026-07-08): https://arxiv.org/html/2607.07980v1
- Google Cloud, DORA AI Capabilities Model (2025): https://cloud.google.com/blog/products/ai-machine-learning/introducing-doras-inaugural-ai-capabilities-model
- Thoughtworks Technology Radar, spec-driven development: https://www.thoughtworks.com/radar/techniques/spec-driven-development
- InfoWorld, four tools for SDD (secondary): https://infoworld.com/article/4171332/four-cutting-edge-tools-for-spec-driven-development.html
- Maggie Appleton, Gas Town (secondary): https://maggieappleton.com/gastown
- codecentric, the Ralph Wiggum loop (secondary): https://codecentric.de/en/knowledge-hub/blog/the-ralph-wiggum-loop-autonomous-code-generation-with-a-fresh-context
