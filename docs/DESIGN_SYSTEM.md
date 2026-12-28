# Momentum — Design System

## 1. Character

Calm, precise, quietly encouraging, and something to touch more than to read. Redesigned in M10.

Principles:

1. **Show, then tell.** A ring, an icon and a number before a sentence. The words live in a tooltip and a screen-reader label.
2. **Cards you can act on.** One thing per card, with its actions on it.
3. **One thing at a time.** Related sections sit behind tabs instead of down one long page.
4. **Numbers are first class.** Tabular figures, clear units.
5. **Motion explains change**, then stops.

## 2. Signature element: the progress ring

A ring in the journey's colour, filled to its completion, with the journey's icon in the middle. It fills smoothly when you log and bounces when full. The thin "momentum line" remains for rows in a list, such as milestones.

## 3. Colour tokens

Defined as CSS variables in `packages/ui/src/tokens.css`. Neutrals are warm greys; the brand colour is one of four palettes, chosen per computer (Settings, This computer). Emerald is the default.

| Token            | Light     | Dark      |
| ---------------- | --------- | --------- |
| `bg`             | `#F7F7F5` | `#121313` |
| `surface`        | `#FFFFFF` | `#1B1D1D` |
| `surface-sunken` | `#EFEFEC` | `#0D0E0E` |
| `border`         | `#E3E3DE` | `#2C2F2F` |
| `text`           | `#171A19` | `#ECEEED` |
| `text-muted`     | `#5F6663` | `#9BA29F` |
| `success`        | `#177A50` | `#4CC38A` |
| `warning`        | `#9A5B00` | `#E5A23D` |
| `danger`         | `#C62F3B` | `#F2707A` |

| Palette (`primary`) | Light     | Dark      |
| ------------------- | --------- | --------- |
| Emerald             | `#0B7A55` | `#3DDC9A` |
| Ocean               | `#0369A1` | `#4CC3F7` |
| Ember               | `#B4470F` | `#FF9A52` |
| Graphite            | `#30343A` | `#DFE3E8` |

Every palette passes WCAG AA for its button text and on the page background (lowest ratio 5.0).

Heatmap uses five steps of one green, each distinguishable in both themes, plus a tooltip and a text value so colour is never the only signal.

Journey accents: eight curated hues, each with a light and dark variant. No free colour picker.

No gradients as decoration. No sidebar translucency (see DECISIONS.md).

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
- Radius: 10 controls, 16 cards; pills and icon buttons are round.
- Depth from borders and surface steps; cards that open lift under the pointer.

## 6. Layout

```text
┌──────┬──────────────────────────────────────┐
│ Icon │                                      │
│ rail │  Content, centred, max 896 px        │
│ 76px │  grids of 2 or 3 cards               │
└──────┴──────────────────────────────────────┘
```

The rail holds Today, Journeys, Focus, Journal, Insights and Ideas, then search, inbox, settings and the sync state. A name appears beside an icon under the pointer. Insights holds Overview, Analytics, Timeline, Shop and Achievements; Settings holds Preferences, This computer, Account, Devices and Server.

Minimum window 900 × 600. Platform differences are tokens and small adapters, not separate pages: on macOS the title bar is overlaid and `--titlebar` leaves room for the traffic lights; Windows keeps its native title bar (snapping, maximise and accessibility work for free).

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

| Keys        | Action                                   |
| ----------- | ---------------------------------------- |
| Mod K       | search: open a screen or journey, add 1  |
| Mod N       | new journey                              |
| Mod Shift N | new journal entry (macOS menu)           |
| Mod ,       | settings                                 |
| Mod 1–6     | sidebar sections                         |
| Mod Shift M | search from any app (off until turned on) |

## 9. Required states

Every data view designs **loading** (skeleton in the final shape), **empty** (an icon, a few words and one action), **error** (what happened, retry, request ID), and **offline** (cached data with its age).

## 10. Accessibility

WCAG AA contrast; visible focus ring; everything reachable by keyboard; labels on icon buttons; charts have a text or table alternative; respects system theme, reduced motion and text scaling.

Icons are Lucide, 16 px and 18 px. No emoji as interface icons.

## A journey's page

In order: the header (ring, name, streak, freezes, and the box for logging), the activity heatmap, then tabs: History, Tasks, Plan and Manage. History is a timeline grouped by day. Time is logged by typing or by dragging a dot along a track in steps of five minutes, with the value shown above the dot.

