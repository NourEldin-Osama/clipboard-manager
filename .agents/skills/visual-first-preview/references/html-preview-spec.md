# Interactive HTML Preview & PNG Board Reference Spec

## 1. Interactive HD HTML (`docs/previews/<name>-before-after.html`)

### Required Controls & Features
- **RTL/LTR Direction:** Match the user's primary review language (`dir="rtl"` for Arabic). Set `direction: ltr` on SVG `<svg class="pic">` and monospace name pills (`.route`).
- **Tab Bar:** One pill tab per section with count badge (`<span class="cnt">N</span>`).
- **Toolbar:**
  - Color Legend: red dashed swatch (`قبل`) + green solid swatch (`بعد ✓`).
  - Layout Toggle (`#toggleLayout`): switches full-window pairs between `grid-template-columns: 1fr 1fr` (side-by-side) and `1fr` (stacked full-width 100%). Popup pairs stay 2-up (`repeat(2, minmax(0, 480px))`).
  - Arrow Toggle (`#toggleAnn`): toggles `.hide-ann` on the root wrapper to cleanly hide/show all `.ann`, `.hb`, and `.ha` overlays.
- **Numbered SVG Pins & Arrows:**
  - Use `<svg viewBox="0 0 W H">` wrapping `<use href="#shot-..."/>` + highlight `<rect>` + `<g class="pin ann" data-pin="ID">`.
  - Keep pin radius proportional: about `2%` of the picture's width.
  - Shorten the arrow start point by `r + 2` from the circle center so the line starts cleanly at the circle rim and ends at `(tx, ty)` with `<marker>` arrowhead.
  - Use `vector-effect: non-scaling-stroke` on `.hb`, `.ha`, `.arr`, `.pin-ring`.
- **Hover & Click Popover:**
  - Hovering (`mouseenter`) any SVG pin OR chip opens `#popover` anchored near the element, clamped inside `(8px, viewport - width - 8px)` horizontally and flipping above if near the bottom edge.
  - Clicking pins/locks the popover (`pinnedId`); clicking outside, clicking `×`, or pressing `Escape` closes it.
  - Content structure (strictly concise):
    - Header: numbered badge + short title + status pill (`تم التنفيذ ✓` or priority `P0`/`P1`).
    - Row 1 (soft red): `قبل:` + 1 line.
    - Row 2 (soft green): `بعد:` + 1 line.
    - Footer: the name of the screen, monospace (`dir="ltr"`).
- **1:1 Lightbox:** Clicking `تكبير 🔍` opens a centered modal displaying the raw HD `<image>` href at full native resolution; closes on backdrop click, `×`, or `Escape`.

### Safe CSS Constraints (for T3 `html_render` compatibility when used inline)
- Never use `vh`, `vb`, `vmax`, `svh`, `dvh`, `lvh`, or `height: 100%` on `html`/`body`.
- Leave `html`/`body` background `transparent` in inline chat cards (use T3 theme CSS vars `--foreground`, `--card`, `--secondary`, `--border`, `--popover`, `--radius`); apply a clean light page canvas only in standalone browser archives.

---

## 2. Per-Section HD PNG Cards (`docs/previews/cards/<section>.png`)

### Layout Proportions
- Fixed canvas width: `1440px`, captured at `deviceScaleFactor: 1.5` → **`2160px` wide lossless PNG**.
- Max **2–3 screens** per PNG card so vertical aspect ratio stays comfortable in chat.
- **Full-window row:** 2 equal columns (`Before` + `After`, each ~`660px` CSS / `990px` physical) with a multi-column grid of numbered `قبل / بعد` note cards directly below.
- **Popup row:** 3-column grid (`480px Before` | `480px After` | `1fr Notes stack`).

### Image Encoding Parameters (Zero Blur)
- **Offline HD HTML archive:** `ffmpeg -vf "scale='min(1600,iw)':-2:flags=lanczos" -c:v libwebp -preset text -quality 90 -compression_level 6`
- **PNG Board Cards:** Embed the untouched before and after PNG files of the picture tool directly into the temporary board HTML before capturing via headless Chromium/Edge (`Page.captureScreenshot({ format: "png", captureBeyondViewport: true })`).
- **Windows Headless Edge Flags:** `--headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage --hide-scrollbars`. Always close the browser you started, also after an error.
