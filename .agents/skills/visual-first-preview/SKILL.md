---
name: visual-first-preview
description: >-
  Present UI/UX audits, design proposals, and before-and-after implementation results
  using a Visual-First, low-cognitive-load format: real HD screenshots with numbered
  callout arrows, red-dashed Before vs green After highlights, interactive hover/click
  popups in an offline HD HTML preview, and razor-sharp lossless PNG cards
  embedded directly in chat (never blurry downscaled thumbnails). Use whenever the user
  asks for visual UI/UX explanations, Before/After comparisons, or visual verification
  after changes to the app's UI.
---

# Visual-First Before/After Preview Skill

Present UI/UX findings and completed changes **visually first**, minimizing reading load so the user can scan every change in seconds.

---

## Core Rules (Mandatory)

1. **Visual First, Text Second:**
   - Lead with visuals — NEVER write long walls of text explaining UI issues or changes.
   - Keep the text reply below visuals to **3–5 concise lines max** (in the user's language, e.g., clear Egyptian Arabic with natural English technical terms). Never repeat what is already shown in the visual.
2. **Real HD Screenshots Only (Zero Blur):**
   - Take every picture of the app with the picture tool in `D:\clipboard-manager-picture-tool` (read its `README.md`). It draws the real screens without a window, at twice the size, as lossless PNG. Never photograph the app's window or the user's screen.
   - **Preserve original HD Before screenshots** before editing code so Before and After share identical crispness.
   - **Never double-compress** or downscale a picture of the full window below `640px`, or of the popup below `480px`.
3. **Numbered Arrows + Color Convention:**
   - **Before (Red dashed):** `.hb` (`stroke: #D0382B; stroke-dasharray: 8 5`), red circular numbered pins (`1`, `2`, `3`...) with arrows pointing precisely at each problem area.
   - **After (Green solid):** `.ha` (`stroke: #116A38`), green circular numbered pins with matching numbers pointing at the exact fix.
   - Every arrow number maps to a **concise 2-line explanation**:
     - `قبل:` 1 short sentence describing the old problem.
     - `بعد:` 1 short sentence describing the fix.
4. **Dual-Output Delivery (Solves Chat Blur Completely):**
   Because inline chat HTML renderers (`html_render`) enforce strict byte caps (e.g., `512 KB`) and disallow local image paths outside full-access threads, putting 15–30 Base64 images into one inline HTML causes extreme compression blur (`420px q=28`) or base64 corruption. Always deliver **BOTH**:
   - **Output A — Full Interactive HD Offline HTML** (`docs/previews/<name>-before-after.html`):
     - No size cap on disk! Embed all Before & After screenshots at **full HD (`1280–1600px`, WebP `-preset text -quality 90`)**.
     - Must include:
       1. **Section Tabs** (e.g., popup, full window, menus, messages, settings, Arabic) so each view stays uncluttered.
       2. **Toggle Arrows Button** (`إخفاء / إظهار الأسهم والأرقام`).
       3. **Layout Toggle Button** (`مقارنة جنب بعض` / `تكبير 100%`).
       4. **Hover & Click Popups** on every numbered arrow/pin AND chip strip showing `قبل:` + `بعد:` + the name of the screen.
       5. **1:1 Click-to-Zoom Lightbox** on every screenshot.
     - Verify in headless browser with **0 console/runtime errors**.
   - **Output B — Crisp Per-Section Visual Board PNGs in Chat** (`docs/previews/cards/<section>.png`):
     - Render **one dedicated HD PNG card per section** (splitting large sections with 4+ screens into 2–3 screen sub-cards so thumbnails stay readable even before zooming).
     - Render at **`1440px` CSS width × `1.5×` DPR (`2160px` wide lossless PNG)** directly from the original HD Before & After screenshots using headless Edge/Chromium.
     - Each PNG board contains:
       - Header strip with the section's title, screen/fix count, and Before/After color legend.
       - Side-by-side HD Before & After screenshots (with red dashed / green solid boxes and numbered pins + arrows).
       - Clean numbered **`قبل / بعد` callout cards** directly beneath each pair (or in a 3rd column beside popup pairs) so every arrow is readable even statically.
     - Embed every PNG card directly in chat using Markdown image syntax with absolute paths (`![Section title](D:/path/to/card.png)`).
   - **When to use `html_render` inline in chat:**
     - Use `html_preview` -> `html_render` ONLY when showing a single lightweight interactive mockup/chart or when the thread supports `path` (full-access) OR the total inline HTML fits under `60 KB` with every image staying `≥ 640px` for the full window / `≥ 480px` for the popup (`libwebp -preset text -quality 50+`). Never sacrifice image sharpness to fit inside `512 KB`.

---

## Step-by-Step Workflow

### Step 1 — Capture HD Before Screenshots (Before Any Code Changes)
- List the groups with `uv run picture.py groups`, then take every group the change touches, in English (`en-`), dark (`dark-`) and Arabic (`ar-`):

  ```powershell
  cd D:\clipboard-manager-picture-tool
  uv run picture.py shoot en-popup dark-popup ar-popup --out pictures/<name>-before
  ```

- Keep these pictures untouched until the user has seen the result.
- If a screen is missing, add it to `pictures.rs` in the tool, not to the project.

### Step 2 — Audit or Implement & Capture HD After Screenshots
- **If auditing (before editing code):** draw proposed After overlays/mockups over the HD Before screenshots (see `ui-ux-preview` if available) and get user approval.
- **If implementing:** apply the edits, run the project's checks (`cargo fmt --check`, clippy and the tests, as in `CLAUDE.md`), then take the same groups with `--out pictures/<name>-after`. The clock and the items are fixed, so only the change differs. `uv run picture.py compare <before> <after>` lists the pictures that changed.
- **Visually inspect EVERY captured After screenshot** before building previews; fix any clipped text, right-to-left or spacing defect immediately and re-capture.

### Step 3 — Build Output A (Interactive HD HTML Archive)
- Build a single self-contained HTML file in `docs/previews/<name>-before-after.html`.
- Encode images with `ffmpeg -vf "scale='min(1600,iw)':-2:flags=lanczos" -c:v libwebp -preset text -quality 90 -compression_level 6`.
- Follow all interactive & layout rules in [references/html-preview-spec.md](./references/html-preview-spec.md).
- Verify in headless Chromium/Edge: `0` console errors, all tabs switch, popups stay inside viewport bounds, toggle arrows works, lightbox opens/closes on Escape.

### Step 4 — Render Output B (2160px Per-Section HD PNG Cards)
- Group screens by section (max 2–3 screens per PNG board so aspect ratio stays comfortable).
- Render each board HTML at `width: 1440`, `deviceScaleFactor: 1.5` (`captureBeyondViewport: true`) with headless Edge to `docs/previews/cards/<section>.png`.
- **Inspect every generated PNG with the file-reading tool** to confirm:
  - Zero arrow/box overlap over critical text.
  - Sharp, crisp Arabic & English rendering.
  - Accurate pin numbers matching the `قبل / بعد` cards.

### Step 5 — Deliver Concisely in Chat
1. Link the full interactive HD HTML file (`[name-before-after.html](file:///...)`).
2. Embed each crisp PNG card with a short `###` heading and `![caption](abs/path/to/card.png)`.
3. End with **1–2 lines** asking which pin/screen the user wants adjusted next (or which round to implement).

---

## Quality Checklist Before Sending
- [ ] All Before & After pictures taken with the picture tool (no upscaling blur).
- [ ] Interactive HTML archive saved in `docs/previews/` with tabs, arrow toggle, hover/click popups, layout toggle, and 1:1 lightbox; verified with 0 runtime errors.
- [ ] One HD `2160px` PNG card per section (max 3 screens/card), visually inspected via the file-reading tool.
- [ ] Arrows point accurately and do not obscure the text they highlight.
- [ ] Reply text is concise (≤ 5 lines around the visuals).
- [ ] `docs/previews/` stays out of commits unless the user asks for it.
