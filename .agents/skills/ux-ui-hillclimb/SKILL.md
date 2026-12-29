---
name: ux-ui-hillclimb
description: >-
  Improve Clipboard Manager's screens in rounds: real pictures, honest scores from
  an independent council of models, fixes, and a before-and-after report. Use when
  the user asks to audit, polish, hill-climb, or council-review the app's UI or UX.
---

# UX/UI hill-climb with a design council

Improve the app's screens in rounds. Each round takes real pictures, asks independent judges, fixes what they found, and shows the result as before and after.

## Core rules

1. **Honest scores only.** Never tell a judge which score you hope for. Report the exact scores and the remaining `P0 / P1 / P2` findings word for word.
2. **The project's rules come first.** Follow `CLAUDE.md`, above all its rules on interface texts, right-to-left, icons and panel fills, and the decisions in `docs/WORK-PLAN.md`. A change that breaks a decision needs the user's yes.
3. **Ask before changing the app.** Show the proposed changes and wait for the user's yes, unless the user already asked for exactly these changes.
4. **Nothing gets worse.** Every round passes the project's checks before new pictures are taken.
5. **At most two agents build at the same time.** Agents that only read or judge pictures don't count.

## Step 1: Take the before pictures

Use the picture tool in `D:\clipboard-manager-picture-tool` (read its `README.md`). It draws the real screens without a window, with made-up items and a fixed clock, at twice the size.

1. Take the pictures **before any code changes**, in a folder of their own:

   ```powershell
   cd D:\clipboard-manager-picture-tool
   uv run picture.py groups
   uv run picture.py shoot en-popup dark-popup ar-popup --out pictures/<round>-before
   ```

2. Cover English (`en-`), dark (`dark-`) and Arabic, right to left (`ar-`), for the popup, the full window, the menus, the messages and the settings, as far as the round touches them.
3. If a screen or a state is missing, add it to `pictures.rs` in the tool, not to the project.
4. Look for clipped or overlapping text, wrong right-to-left order, and contrast below `4.5:1` for body text or `3:1` for large text and icons.

## Step 2: Ask the council

Send the judges out in parallel. They only read pictures and never edit files.

**The council, chosen by the user.** Use no other model, and say so if one is unavailable:
- `claudeAgent/claude-opus-5-6`
- `claudeAgent/claude-fable-5-2`
- `claudeAgent/claude-sonnet-5-6`

Give every judge the folder, the full list of files and the project's rules that apply. Ask for:

1. **Seven scores** from `0.0` to `10.0`, and their average: visual hierarchy, typography, color, contrast, spacing, icons, usability.
2. **Rules check:** `PASS` or `FAIL` for each project rule you listed.
3. **Top three strengths**, only what the pictures show.
4. **Remaining defects**, each with its file name and place: `P0` (lost data, privacy or a broken flow), `P1` (a visible defect that harms use) and `P2` (small polish).

## Step 3: Fix in rounds

1. First fix every `P0` and `P1`, and the defects that several judges share.
2. Run the project's checks:

   ```powershell
   cargo fmt --check
   cargo clippy --locked --all-targets --config ci/fast-build.toml -- -D warnings
   cargo test --locked --config ci/fast-build.toml
   ```

3. Take the same groups again with `--out pictures/<round>-after`. `uv run picture.py compare <before> <after>` lists the pictures that changed: check that no other screen changed by accident.
4. Look at every changed picture yourself before you ask the council again.
5. Repeat until no judge reports a `P0` or `P1`, or until the scores stop rising. Report the real scores either way.

An agent that builds works in its own Git worktree and passes `--from <worktree>` and its own `--copy <name>`.

## Step 4: Show the result

Use the [visual-first-preview](../visual-first-preview/SKILL.md) skill, with a small table of the council's scores for each round.
