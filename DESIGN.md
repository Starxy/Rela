---
name: Rela
description: Quiet native laboratory network utility built around warm paper surfaces, single-signal cobalt, and 8P8C gold contacts.
colors:
  paper: "#faf9f5"
  surface: "#ffffff"
  surface-subtle: "#f2f1ec"
  ink: "#1e283c"
  muted: "#58657a"
  line: "#e3e6ed"
  edge: "#c4cbd7"
  edge-hover: "#96a2b5"
  action: "#3b57ba"
  action-hover: "#2f479e"
  on-action: "#ffffff"
  tint: "#edf2fc"
  success: "#1b6b50"
  attention: "#8a5210"
  contact: "#eeb954"
  error: "#a1353e"
  danger-fill: "#b43a44"
  danger-hover: "#992f38"
  on-danger: "#ffffff"
  disabled: "#e8ebf0"
  disabled-ink: "#687385"
typography:
  hero:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif"
    fontSize: "1.5rem"
    fontWeight: 600
    lineHeight: 1.22
    letterSpacing: "-0.015em"
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 400
    lineHeight: 1.5
  ui:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif"
    fontSize: "0.875rem"
    fontWeight: 500
    lineHeight: 1.45
  meta:
    fontFamily: "-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 400
    lineHeight: 1.4
  data:
    fontFamily: "Barlow, -apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 600
    lineHeight: 1.4
    fontFeature: "tnum"
  mono:
    fontFamily: "ui-monospace, 'SFMono-Regular', Menlo, Consolas, monospace"
    fontSize: "0.8125rem"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "tnum"
rounded:
  sm: "6px"
  md: "8px"
  lg: "12px"
  pill: "9999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
  2xl: "24px"
  3xl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.action}"
    textColor: "{colors.on-action}"
    typography: "{typography.ui}"
    rounded: "{rounded.md}"
    padding: "8px 14px"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.action-hover}"
    textColor: "{colors.on-action}"
  button-secondary:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.ui}"
    rounded: "{rounded.md}"
    padding: "8px 14px"
    height: "36px"
  button-secondary-hover:
    backgroundColor: "{colors.surface-subtle}"
    textColor: "{colors.ink}"
  button-destructive:
    backgroundColor: "{colors.danger-fill}"
    textColor: "{colors.on-danger}"
    typography: "{typography.ui}"
    rounded: "{rounded.md}"
    padding: "8px 14px"
    height: "38px"
  button-destructive-hover:
    backgroundColor: "{colors.danger-hover}"
    textColor: "{colors.on-danger}"
  power-control:
    backgroundColor: "{colors.action}"
    textColor: "{colors.on-action}"
    typography: "{typography.meta}"
    rounded: "{rounded.pill}"
    size: "68px"
    padding: "6px 3px"
  power-control-online:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.muted}"
    rounded: "{rounded.pill}"
    size: "68px"
  input-credential:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.md}"
    padding: "2px 3px 2px 0"
  toggle-switch:
    backgroundColor: "{colors.surface-subtle}"
    rounded: "{rounded.pill}"
    width: "36px"
    height: "22px"
    padding: "2px"
  toggle-switch-checked:
    backgroundColor: "{colors.action}"
    textColor: "{colors.on-action}"
  resource-entry:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    typography: "{typography.title}"
    rounded: "{rounded.lg}"
    padding: "12px 16px"
  connection-socket:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.on-action}"
    rounded: "{rounded.sm}"
    width: "20px"
    height: "17px"
  connection-socket-active:
    backgroundColor: "{colors.contact}"
    textColor: "{colors.attention}"
  connection-socket-complete:
    backgroundColor: "{colors.action}"
    textColor: "{colors.on-action}"
  notice-toast:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    typography: "{typography.ui}"
    rounded: "{rounded.md}"
    padding: "4px 4px 4px 12px"
  notice-toast-error:
    backgroundColor: "{colors.danger-fill}"
    textColor: "{colors.on-danger}"
---

# Design System: Rela

## Overview

**Creative North Star: "The Quiet Patch Panel"**

Rela is a restrained, quiet native desktop network utility housed inside a fixed `400 × 580` frame. Its visual language draws from a clean laboratory patch panel: warm paper-toned ground, crisp white interactive surfaces, hairline borders that carry structure without visual noise, and disciplined telemetry typography that lets network state read in a single glance.

Color is treated as instrumentation rather than decoration. Signal Cobalt (`action`) marks the primary action, keyboard focus, and confirmed readiness, while 8P8C Contact Gold (`contact`) briefly seats each active handshake stage inside the connection path. The interface explicitly rejects marketing hero banners, neon VPN glows, solid full-card accent floods, glassmorphism, and decorative motion.

**Key Characteristics:**
- Warm-paper light canvas paired with deep slate-navy dark mode, both maintaining crisp ≥4.5:1 body contrast.
- Single-signal Cobalt accent strictly reserved for primary actions, focus indicators, and small ready accents.
- Fixed 5-role UI type scale paired with tabular `Barlow` metrics and monospace addresses for zero-jitter telemetry.
- Unified `20px` single-axis horizontal gutter aligning headers, scroll regions, and footers across every view.
- Flat tonal layering with hairline borders at rest; shadows reserved exclusively for floating toasts and modal dialogs.
- Crisp `120–160ms` functional motion with full `prefers-reduced-motion` fidelity and native forced-colors fallbacks.

## Colors

A warm-neutral instrumentation palette anchored by Signal Cobalt for primary action and three quiet semantic tones for live network state.

### Primary
- **Signal Cobalt** (`action`, `#3b57ba`): Primary call-to-action fills, idle power control, keyboard focus rings, completed connection sockets, and interactive link labels.
- **Deep Cobalt** (`action-hover`, `#2f479e`): Hover fill on primary buttons and the idle power control.
- **Signal White** (`on-action`, `#ffffff`): Foreground text and icons rendered over Signal Cobalt fills.
- **Cobalt Wash** (`tint`, `#edf2fc`): Quiet hover surface for secondary, text, and icon buttons, inline banners, SSH card hover feedback, and the ready resource icon well.

### Secondary
- **8P8C Contact Gold** (`contact`, `#eeb954`): Active modular socket fill inside the four-step connection path, echoing seated RJ-45 brass pins.
- **Link Pine** (`success`, `#1b6b50`): Confirmed reachable TCP ports, valid pasted credentials, copied inline confirmation, and passing diagnostic checks.
- **Amber Signal** (`attention`, `#8a5210`): Active connection stage label, custom-route indicator dot, timed-out or unreachable port statuses, and diagnostic items needing attention.
- **Signal Crimson** (`error`, `#a1353e`): Inline validation alerts, failed connection headings, invalid input borders, and destructive text actions.
- **Alert Crimson** (`danger-fill`, `#b43a44`): Solid fill for destructive confirmation buttons and error notification toasts.
- **Alert Crimson Hover** (`danger-hover`, `#992f38`): Hover fill for destructive confirmation buttons, replacing underline decoration on solid fills.
- **Danger White** (`on-danger`, `#ffffff`): Foreground label color over Alert Crimson fills.

### Neutral
- **Warm Paper** (`paper`, `#faf9f5`): Application window ground, pinned page headers, and pinned page footers.
- **Crisp Surface** (`surface`, `#ffffff`): Inputs, secondary buttons, toggle tracks, modal dialogs, and the primary resource entry card.
- **Recessed Paper** (`surface-subtle`, `#f2f1ec`): Quiet icon wells at rest, protocol pills, and diagnostic loading skeleton bars.
- **Deep Slate Ink** (`ink`, `#1e283c`): Primary headings, body copy, and inverted info toast background.
- **Muted Slate** (`muted`, `#58657a`): Secondary descriptions, metadata labels, inactive icons, and unprobed states.
- **Hairline Divider** (`line`, `#e3e6ed`): Structural 1px separators between sections, rows, metrics, and card boundaries.
- **Control Edge** (`edge`, `#c4cbd7`): Resting 1px border on text inputs, toggle switches, online power control, and sockets.
- **Control Edge Hover** (`edge-hover`, `#96a2b5`): Gentle hover border reinforcement on resting inputs and cards.
- **Disabled Track** (`disabled`, `#e8ebf0`): Background fill on disabled primary, secondary, and power buttons.
- **Disabled Slate** (`disabled-ink`, `#687385`): Muted foreground text on disabled controls.

### Dark Mode Palette
Under `@media (prefers-color-scheme: dark)`, the system shifts to a calm slate-navy floor (`paper` `#151c28`, `surface` `#1d2637`, `surface-subtle` `#242f44`) with lifted cool-white ink (`ink` `#edf1f9`, `muted` `#a3b1c6`), calibrated hairlines (`line` `#2c384e`, `edge` `#41506b`, `edge-hover` `#5b6d8c`), brightened Cobalt (`action` `#9bb3fa`, `action-hover` `#b3c6fc`, `on-action` `#132042`, `tint` `#25334e`), legible semantic signals (`success` `#84d4ae`, `attention` `#f0c27b`, `contact` `#f0c062`, `error` `#ff9ea3`, `danger-fill` `#d9535e`, `danger-hover` `#e66b75`, `on-danger` `#ffffff`), disabled tones (`disabled` `#293449`, `disabled-ink` `#8d9bb2`), and deeper modal scrim (`rgb(6 10 20 / 62%)` vs. light `rgb(20 28 45 / 40%)`). Dark mode applies subtle perceptual compensation on body copy (`letter-spacing: 0.005em`, `line-height: 1.54`).

### Named Rules
**The Single-Signal Rule.** Cobalt `action` is reserved strictly for primary CTAs, active focus, and ready status indicators — never large promotional fills.
**The Warm Paper Floor Rule.** Canvas stays warm `#faf9f5` light / `#151c28` dark; controls elevate quietly onto `surface` / `surface-subtle` via hairlines rather than drop shadows.

## Typography

**UI / Body Font:** System native sans (`-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Microsoft YaHei UI', 'Noto Sans CJK SC', sans-serif`)
**Data Font:** `Barlow` SemiBold (`600`), bundled locally via `@fontsource/barlow/latin-600.css`, falling back to the system UI stack
**Mono Font:** System monospace (`ui-monospace, 'SFMono-Regular', Menlo, Consolas, monospace`)

**Character:** Crisp native Chinese and Latin legibility anchored by a compact five-step fixed scale; `Barlow` gives numeric telemetry (virtual IPs, latencies, brand wordmark, timestamps) clean tabular precision without turning the whole UI into a cockpit.

### Hierarchy
- **Hero** (`600`, `1.5rem`, line-height `1.22`, letter-spacing `-0.015em`): Primary connection status heading on Home and welcome heading on Onboarding; balanced wrapping.
- **Title** (`600`, `1.0625rem`, line-height `1.3`): Sub-page header titles, section headings, resource entry title, and confirmation dialog titles.
- **Body** (`400`, `0.9375rem`, line-height `1.5`): Default reading copy, input values, diagnostic check headings, and detail values.
- **UI** (`500`, `0.875rem`, line-height `1.45`): Control labels, button captions (`600` on solid/outlined buttons), descriptions, and notification toasts.
- **Meta** (`400`, `0.8125rem`, line-height `1.4`): Helper hints, port probe labels, manifest sync timestamps, connection-path captions, and privacy notes.
- **Data** (`600`, `1.0625rem`, line-height `1.4`, `Barlow`, `font-variant-numeric: tabular-nums`): Metric card readouts, clickable virtual IP, and diagnostic timestamps.
- **Mono** (`400`, `0.8125rem`, line-height `1.5`, `font-variant-numeric: tabular-nums`): Resource `host:port` endpoints and technical telemetry values in Connection Details (virtual IP, probe target, gateway, active peers, engine version).

### Named Rules
**The Fixed-Scale Rule.** All text snaps to the 5 fixed rem roles; no fluid `clamp()` headings inside the `400 × 580` utility frame.
**The Tabular Telemetry Rule.** Virtual IPs, latencies, port endpoints, resource counts, and timestamps always enable `tabular-nums`.

## Layout

Rela runs in a fixed, non-resizable `400 × 580` desktop window organized as a `100dvh` vertical flex column (`overflow: hidden` on the root frame). Secondary pages pin a `54px` top header and an optional bottom action footer on the warm paper ground while only the middle content region scrolls independently (`overflow: auto`, `scroll-padding: 12px`).

A single horizontal gutter (`20px`, tightening to `14px` at the `340px` compact breakpoint) aligns brand bars, page headers, form stacks, list dividers, and footer actions onto one vertical axis. Home stacks five quiet bands: a `54px` brand bar, connection summary paired with the `68px` power control and four-column connection path, the resource entry card, a three-column hairline-divided metrics strip, and a pinned bottom shortcuts bar. Below `285px` narrow widths, heading rows and resource footers wrap cleanly, detail key-value rows stack to one column, and footer buttons grow evenly.

### Named Rules
**The Single-Axis Gutter Rule.** Headers, scroll regions, and footers align to one `20px` horizontal gutter across all six views.

## Elevation & Depth

Depth is expressed through flat tonal layering and crisp 1px hairlines rather than drop shadows. The warm paper ground (`paper`) sits behind elevated crisp controls (`surface`) and quietly recessed badges or skeleton bars (`surface-subtle`). Resting cards, inputs, and buttons carry zero shadow.

Shadows appear solely when an element genuinely leaves the document plane to float above scroll content or interrupt the user for destructive confirmation.

### Shadow Vocabulary
- **Notice Toast** (`box-shadow: 0 8px 24px rgb(20 28 45 / 16%), 0 1px 3px rgb(20 28 45 / 10%)`): Floating status and error overlay anchored above pinned footers so appearance never shifts underlying buttons.
- **Confirm Dialog** (`box-shadow: 0 16px 40px rgb(20 28 45 / 22%), 0 2px 6px rgb(20 28 45 / 12%)`): Centered modal alert dialog paired with a translucent backdrop scrim (`rgb(20 28 45 / 40%)` light, `rgb(6 10 20 / 62%)` dark) for credential clearing and service uninstallation.

### Named Rules
**The Tonal-First Rule.** Flat tonal layering at rest; shadow appears exclusively on floating `.notice` toasts and modal `<dialog>` confirmations.

## Shapes

Corners follow a four-step hierarchy calibrated to element scale: small `6px` corners (`sm`) for inline badges, copyable IP buttons, and modular sockets (`5px 5px 7px 7px` stepped plug profile); medium `8px` corners (`md`) for buttons, inputs, inline notices, toasts, and the `36 × 36px` resource icon well; generous `12px` corners (`lg`) for the resource entry card and confirmation dialog; and full pill/circle (`9999px`) for toggle switches, status dots, and the `68px` circular power control.

Borders stay thin and crisp at `1px`: subtle `line` for passive section dividers, `edge` for interactive control boundaries, `edge-hover` on pointer hover, and `action` (or `2px` focus outline with `3px` offset) on keyboard focus. Collapsible disclosures use a single top hairline divider rather than competing double strokes.

## Components

Every interactive component communicates state cleanly through color, stroke, and brief `120–160ms` functional motion (`cubic-bezier(0.22, 1, 0.36, 1)`). Under `prefers-reduced-motion: reduce`, keyframe animations, spatial transforms, and view transitions stop while gentle `100ms` color and opacity transitions preserve clarity.

### Buttons
Quiet tactile clarity without hover bounce.
- **Shape:** Medium rounded rectangle (`8px` radius); minimum `36px` height (`38px` in pinned footers, `44px` on onboarding submit).
- **Primary:** Solid Signal Cobalt (`action`) with Signal White (`on-action`) semibold text, `8px 14px` padding; darkens to Deep Cobalt (`action-hover`) on hover and settles gently (`scale(0.985)`) on active press.
- **Secondary:** Crisp white (`surface`) with `1px` `edge` border and Deep Slate Ink (`ink`) label; shifts quietly to Recessed Paper (`surface-subtle`) and `edge-hover` border on hover.
- **Text & Icon Actions:** Borderless `36 × 36px` icon targets (`18px` icons, hovering to `surface-subtle`/`ink`) and compact text actions (`4px 8px`, hovering to `tint`/`action`).
- **Destructive:** Solid Alert Crimson (`danger-fill`) with white text (`on-danger`), darkening cleanly to `danger-hover` on hover (no underline decoration).
- **Power Control:** Centered `68 × 68px` circular toggle (`aspect-ratio: 1`, `22px` icon). Idle state uses solid Signal Cobalt; connected and in-progress states sit on `surface` with a `1px` `edge` ring and `muted` ink that tints quietly on hover and settles (`scale(0.98)`) on active press without lifting.

### Inputs & Credential Fields
Clean hairline boundaries that stay calm until engaged.
- **Standard Inputs & Textareas:** Crisp `surface` background, `1px` `edge` stroke, `8px` radius, `9px 11px` padding. Hover deepens the stroke to `edge-hover`; focus snaps crisply to `action`; invalid entries shift the border to `error`.
- **Credential Box:** Composite rounded input shell (`8px` radius, `2px 3px 2px 0` padding) combining a borderless password field with an inline Cobalt Paste button on the right, highlighting the unified shell border on `:focus-within` or validation error.
- **Toggle Switch:** Pill track (`36 × 22px`, `2px` inset padding, `1px` `edge` border, `surface-subtle` track at rest) housing a `16px` circular thumb that slides smoothly (`14px` travel over `160ms`) as the track fills with Signal Cobalt when checked.

### Cards & Containers
Flat tonal containers organized by hairlines instead of nested boxes.
- **Resource Entry Card:** Full-width `12px`-rounded `surface` card (`12px 16px` padding, `1px` `line` border) with a `36 × 36px` leading icon well (`8px` radius, `surface-subtle` fill, `20px` icon). When connected and ready, the card stays calmly on `surface` while the border mixes Cobalt subtly and the icon well shifts to `tint` with Cobalt icon — never flooding the whole card in solid blue.
- **Resource Rows:** Hairline-separated list items displaying name, right-aligned tabular probe status (`success` when reachable, `attention` when timed out or unreachable, `muted` before probing), description, quiet `surface-subtle` protocol pill (`4px` radius, `1px 6px` padding), selectable monospace endpoint, and SSH copy hint or Web/NAS copy & open controls.
- **Advanced Disclosure:** Single top `1px` `line` separator with a `44px` clickable summary row, rotating `16px` chevron, and a `12px`-gapped inner form grid.
- **Diagnostic Checks & Skeleton:** Hairline-divided 5-item list (`18px` leading status icon + title/status row + detail copy). While diagnostics run, five quiet `surface-subtle` placeholder rows pulse gently in place to match final row height and eliminate layout jump.

### Navigation & Overlays
- **Page Header & Footer:** Pinned `54px` header (`18px` back button, `title` heading, optional right action) and pinned footer separated from the scroll area by `1px` `line` hairlines on the unified `20px` gutter.
- **Floating Notice Toast:** Absolute-positioned `8px`-rounded overlay anchored above any pinned footer (`bottom: 68px` when a footer or shortcuts bar is present, `12px` otherwise) using `ink`/`paper` for info and `danger-fill`/`on-danger` for errors, with subtle `@starting-style` entrance fade.
- **Confirm Dialog:** Native `<dialog>` (`12px` radius, `20px` padding, `1px` `line` border, `Confirm Dialog` shadow, `--scrim` backdrop) for irreversible credential clear or service uninstall actions.

### Signature Component: Connection Path
A four-step horizontal schematic (`服务` → `节点` → `地址` → `网卡`) connecting four `20 × 17px` modular 8P8C sockets along a `2px` wire track. Pending sockets show three muted brass-pin bars on `paper`; the active handshaking stage fills the socket with 8P8C Contact Gold (`contact`) and seats the dark contact pins downward with a `180ms` tactile drop; completed stages fill the wire and socket in Signal Cobalt (`action`) with a crisp `12px` checkmark. View transitions between pages use progressive `140ms` opacity crossfades when supported and motion is not reduced.

## Do's and Don'ts

### Do:
- **Do** reserve Signal Cobalt (`#3b57ba` light / `#9bb3fa` dark) for primary CTAs, focus rings, completed connection steps, and small ready accents (`The Single-Signal Rule`).
- **Do** align every view's header, scroll content, and footer to the single `20px` horizontal gutter (`14px` below `340px`) (`The Single-Axis Gutter Rule`).
- **Do** snap all copy to the five fixed rem roles (`1.5rem`, `1.0625rem`, `0.9375rem`, `0.875rem`, `0.8125rem`) and enable `tabular-nums` on every IP, latency, port, count, and timestamp (`The Fixed-Scale Rule`, `The Tabular Telemetry Rule`).
- **Do** keep cards and controls flat on `surface` / `surface-subtle` with `1px` hairlines at rest, applying shadows only on floating toasts and modal dialogs (`The Tonal-First Rule`).
- **Do** keep transitions brief (`120–160ms`, `cubic-bezier(0.22, 1, 0.36, 1)`) and honor `prefers-reduced-motion` and `forced-colors` media queries on custom indicators.

### Don't:
- **Don't** flood the ready resource entry card or secondary banners with solid Signal Cobalt backgrounds; accent only the `36 × 36px` icon well and subtle border tint.
- **Don't** introduce fluid `clamp()` font sizes, gradient text, glassmorphism, or decorative ambient halos around buttons or cards.
- **Don't** stack competing double horizontal borders where disclosures meet adjacent groups or pinned footers.
- **Don't** use underline decoration as the hover state on solid destructive buttons; shift fill cleanly from `danger-fill` to `danger-hover`.
- **Don't** allow inline `style=` attributes or external font/stylesheet URLs under Tauri's strict `style-src 'self'` CSP.
