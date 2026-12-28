# Momentum — Product Specification

## 1. Problem

Courses, books, projects and skills get started and not finished. You lose track of how far you got, where you stopped, what comes next, how consistent you were and what you learned.

## 2. Promise

Opening the app answers three questions at once:

1. What should I do today?
2. How far have I come?
3. What exactly should I do next?

## 3. Success criteria

| Goal                  | Measure                                                   |
| --------------------- | --------------------------------------------------------- |
| Logging is effortless | quick progress in under 5 seconds and at most 2 actions   |
| Next step is obvious  | every active journey shows a next action                  |
| Honest motivation     | no XP, streak or heatmap colour without real activity     |
| Forgiving             | minimum effort, rest days, freezes; no guilt language     |
| Trustworthy           | undo everywhere it makes sense; no silent data loss       |
| Fast                  | warm start to usable Today page under 1.5 s on the M3 Air |

## 4. User

One person (a third-year CS student) on a MacBook Air M3 and a Windows laptop, later iPhone and iPad. The data model supports several accounts, but there is no sharing or social feature.

## 5. Concepts

- **Journey** — anything you want to finish or keep doing.
- **Metric** — how it is measured.
- **Daily target / minimum** — a full day, and the smallest day that still counts.
- **Next action** — one concrete sentence: "Watch lecture 27".
- **Idea** — a journey not started yet, kept in the Idea Vault.
- **Active limit** — configurable maximum of active journeys (default 5). At the limit, the app suggests finishing, pausing or archiving one first; you may still override.

## 6. UI page hierarchy

```text
Onboarding (first run)
├── 1 Server address
├── 2 Connection and compatibility check
├── 3 Sign in  /  Create administrator
├── 4 Preferences (timezone, working days, goals, appearance)
└── 5 First journey

Main window
├── Today                    start here · priorities · scheduled · remaining
│                            optional · completed · rest day · minimum mode
├── Dashboard                streaks · level · continue · heatmap · deadlines
│                            neglected · recently completed · week
├── Journeys                 list / grid, filter by status and category
│   └── Journey detail
│       ├── Overview         progress, next action, last journal entry, forecast
│       ├── Plan             tasks, milestones, schedule and targets
│       ├── Activity         history, sessions, calendar, heatmap, trends
│       ├── Journal
│       └── Resources
├── Calendar                 month view, date detail, rest and vacation
├── Focus                    timer, mode, journey picker, today's sessions
├── Journal                  editor, global timeline, search
├── Analytics                day · week · month · year reports
├── Idea Vault               ideas, convert to journey
├── Achievements             level, badges, records, reward history, rewards
└── Settings
    ├── General              timezone, week start, launch at login, tray
    ├── Appearance           theme, density, motion, sidebar
    ├── Goals                active limit, freezes, vacation, sick mode
    ├── Notifications        types, quiet hours, frequency
    ├── Server and sync      address, status, pending changes, retry
    ├── Account and devices
    ├── Data                 export
    └── About                version, updates

Overlays: command palette (⌘K / Ctrl+K) · quick add · quick log · notification inbox
```

A navigation item appears only when the milestone that makes it work has shipped. There are no "coming soon" screens.

## 7. Key flows

**Quick log.** On Today or Dashboard press `+1` on a card, or ⌘K → type a few letters → Enter → amount → Enter. A toast offers Undo.

**Resume a neglected journey.** Its page opens with the last journal entry, next action and a button for the minimum target.

**Minimum effort mode.** A toggle on Today swaps targets to minimums for the day's view. It changes presentation only; a full day is still recorded as full if you do more.

**Rest day.** Mark today as rest; streaks hold.

## 8. Behaviour of feature areas

- **Journey card:** name, progress in units and percent, streak, today's progress against target, remaining, next action; actions `+1`, Continue (opens the next resource), Start Focus.
- **Focus timer:** Pomodoro, stopwatch, countdown, custom; configurable breaks; one session at a time; survives restart; optionally adds its minutes to a time metric.
- **Journal:** Markdown with code blocks, structured fields (all optional), images and attachments.
- **Learning retention:** a course journey can carry secondary metrics — exercises done, understanding (self-rating), revisions, built without help — so "watched everything" and "can do it" are visibly different. Flashcards, spaced repetition and quizzes are future work.
- **Reminders:** fire only while Momentum is running (window or tray). If it is quit, nothing is shown; missed items appear in the inbox on next launch.
- **Tone:** "Your 14-day streak is waiting. One small activity keeps it." Never blame.

## 9. Out of scope for the first releases

Social features, public profiles, email delivery, mobile clients, web client, AI assistant, hardware integration.
