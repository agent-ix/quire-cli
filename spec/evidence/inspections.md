---
id: INS-001
title: "Inspection, analysis and demonstration record"
type: Inspections
---

## Inspections

| ID | Obligation | Who | Commit | Verdict | Note |
|----|------------|-----|--------|---------|------|
| INSP-001 | FR-027-AC-8 | IR-736 reviewer | 2005e457edf9485a0b84f4f30e929a5297f61caa | Pass | Recorded in `reviews/ir-736-check-lock-code-review.md`: the three original consumer AWK checkers returned 0 on the retained split input and the command returned 2. The reviewer read the retained receipts and did not run the demonstration. The commit is the pull request candidate, which was squash-merged and is not on main. |
| INSP-002 | NFR-010-AC-2 | Claude Sonnet 5.6 (coder, PLAT-2764) | 154819d88061c5e55f280bdea989895059b17fc1 | Pass | Listed the tracked files at the commit and the five published `@agent-ix/quire-cli` 0.58.0 packages: no pandoc, typst or mmdr binary, template file, font, Mermaid theme file or reference document. This is also the measure NFR-010-M-3; an inspection row cannot name a metric row. |
