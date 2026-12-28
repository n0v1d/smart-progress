# Momentum — Design System

## 1. Character

Calm, precise, quietly encouraging. A tool you want to open every morning, not a game shouting for attention.

Principles:

1. **Content over containers.** Lists with good spacing before cards. A card only when it groups actions.
2. **One accent at a time.** Neutrals everywhere; the journey's accent marks its progress.
3. **Numbers are first class.** Tabular figures, clear units.
4. **Motion explains change**, then stops.

## 2. Signature element: the momentum line

Each journey shows a thin horizontal track: filled to its completion, with a tick for today's minimum and a second for today's full target just ahead of the fill. It answers "how far" and "what today" in one glance, and replaces large progress rings on every card. This is the app's own identity.

## 3. Colour tokens

Defined as CSS variables in `packages/ui`, consumed through Tailwind. Starting values; contrast is verified in M2.

| Token            | Light     | Dark      |
| ---------------- | --------- | --------- |
| `bg`             | `#FBFBFA` | `#141517` |
| `surface`        | `#FFFFFF` | `#1B1D20` |
| `surface-sunken` | `#F4F4F2` | `#101113` |
| `border`         | `#E6E6E2` | `#2A2D31` |
| `text`           | `#1A1B1E` | `#ECEDEE` |
| `text-muted`     | `#62656B` | `#9BA0A8` |
| `primary`        | `#3D5AFE` | `#7C8CFF` |
| `success`        | `#177A50` | `#4CC38A` |
| `warning`        | `#9A5B00` | `#E5A23D` |
| `danger`         | `#C62F3B` | `#F2707A` |

Heatmap uses five steps of one green, each distinguishable in both themes, plus a tooltip and a text value so colour is never the only signal.

Journey accents: eight curated hues, each with a tested light and dark variant. No free colour picker.

No gradients as decoration. Translucency only in the macOS sidebar, with a solid fallback and a setting to turn it off.

## 4. Typography

| Platform | UI                               | Code          |
| -------- | -------------------------------- | ------------- |
| macOS    | system (`-apple-system`, SF Pro) | SF Mono       |
| Windows  | Segoe UI Variable                | Cascadia Code |

| Style   | Size / line      | Weight |
| ------- | ---------------- | ------ |
| Display | 28 / 34          | 600    |
| Title   | 20 / 28          | 600    |
| Heading | 15 / 22          | 600    |
| Body    | 14 / 20          | 400    |
| Small   | 12 / 16          | 450    |
| Stat    | 24 / 28, tabular | 600    |

No downloaded fonts: nothing remote, smaller app, native feel.

## 5. Space, shape, depth

- 4 px grid: 4, 8, 12, 16, 24, 32, 48.
- Radius: 6 controls, 10 cards, 14 dialogs.
- Depth from borders and surface steps; shadows only on floating layers.
- Row height 36 px (compact 30).

## 6. Layout

```text
┌──────────┬───────────────────────────────┬────────────┐
│ Sidebar  │ Toolbar: title · search · add │            │
│ 220 px   ├───────────────────────────────┤ Inspector  │
│ collapses│ Content, max 960 px reading   │ (optional) │
│ to 56 px │ width                         │ 320 px     │
│ sync dot │                               │            │
└──────────┴───────────────────────────────┴────────────┘
```

Minimum window 900 × 600. Below 1100 px the inspector becomes a sheet and the sidebar collapses.

Platform differences are tokens and small adapters, not separate pages: traffic-light inset on macOS; native title bar on Windows (keeps snapping, maximise and accessibility working for free).

## 7. Motion

| Use                   | Duration                     |
| --------------------- | ---------------------------- |
| Hover, press          | 100 ms                       |
| Panels, menus         | 160 ms                       |
| Progress fill         | 300 ms, ease-out             |
| Milestone celebration | ≤ 1200 ms, once, dismissible |

With "reduce motion", movement becomes a fade or nothing.

## 8. Keyboard

`Mod` is ⌘ on macOS and Ctrl on Windows.

| Keys    | Action             |
| ------- | ------------------ |
| Mod K   | command palette    |
| Mod N   | quick add journey  |
| Mod L   | quick log progress |
| Mod Z   | undo last action   |
| Mod F   | search             |
| Mod ,   | settings           |
| Mod 1–9 | sidebar sections   |
| Mod B   | toggle sidebar     |

## 9. Required states

Every data view designs **loading** (skeleton in the final shape), **empty** (one sentence and one action), **error** (what happened, retry, request ID), and **offline** (cached data with its age).

## 10. Accessibility

WCAG AA contrast; visible focus ring; everything reachable by keyboard; labels on icon buttons; charts have a text or table alternative; respects system theme, reduced motion and text scaling.

Icons are Lucide, 16 px and 18 px. No emoji as interface icons.
