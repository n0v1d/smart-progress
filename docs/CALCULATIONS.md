# Momentum — Progress, Streak and XP Specification

This is the contract for `crates/domain`. Each rule becomes a test. Change this document first, then the code.

## 1. Vocabulary

| Term             | Meaning                                                                                                   |
| ---------------- | --------------------------------------------------------------------------------------------------------- |
| Metric           | Something measured in a journey (videos, pages, minutes). Exactly one is **primary**.                     |
| Event            | One immutable record of progress.                                                                         |
| Local date       | Calendar date in the user's timezone **at the moment the activity happened**. Stored, never recalculated. |
| Schedule version | Scheduled days and targets, valid from a given date.                                                      |
| Credit           | How much work counts toward a given day.                                                                  |

## 2. Events

| Kind      | Example                        | Changes total    | Changes day credit             |
| --------- | ------------------------------ | ---------------- | ------------------------------ |
| `add`     | +1 video, +30 minutes          | adds `amount`    | adds `amount`                  |
| `set`     | "I am on page 125"             | becomes `amount` | adds `amount − previous value` |
| `correct` | "My count was wrong, it is 24" | becomes `amount` | none                           |

- **Remove** voids an event. A voided event is ignored in all calculations but kept.
- **Only today and yesterday can change.** Work can be added for today or yesterday, and only entries of those two days can be removed. Older days are locked, and entries are never edited. The same holds for focus sessions (correct, delete) and for unticking a task.
- An entry made offline keeps the time it was made, and is accepted up to 7 days later.
- Events are folded in order of `(occurred_at, server sequence)`.
- Current value = starting value, then every non-voided event in order.
- Day credit = sum of that day's credit changes, with a minimum of 0.
- `occurred_at` more than 5 minutes in the future is rejected.

**Starting progress is a property of the metric, not an event.** Creating "26 of 100 videos" produces no activity, no streak, no XP and no heatmap colour.

## 3. Completion

| Method                           | Formula                                                                                                                                   |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Count, pages, time, custom units | `(current / target) × 100`                                                                                                                |
| Manual percentage                | the value, 0–100                                                                                                                          |
| Tasks                            | `Σ weight of completed leaf tasks / Σ weight of all leaf tasks × 100` (weight defaults to 1; a parent with subtasks is derived from them) |
| Weighted milestones              | `Σ (weightᵢ × completionᵢ) / Σ weightᵢ`                                                                                                   |
| Habit, open-ended                | no overall percentage; show consistency rate                                                                                              |

- Percentages are clamped to 0–100 and rounded **down** for display, so 99.9% never reads as 100%.
- Remaining = `max(target − current, 0)`.
- Progress is **never shown past the target**: 104 of 100 videos reads 100 of 100. The entries themselves are kept as logged.
- Reaching 100% **completes the journey** at once, if it is active or paused. If removing an entry, unticking or adding a task takes it below 100% again, a journey completed this way becomes active again. One you completed yourself stays completed.

Worked example (weighted milestones): `0.10×100 + 0.35×75 + 0.40×50 + 0.15×0 = 10 + 26.25 + 20 + 0 = 56.25%`.

Multiple metrics: only the primary one drives percentage, daily targets and streak. Secondary metrics are tracked and charted.

### Tasks

- A **leaf** is a task with no subtasks. Subtasks go one level deep. A parent is done when all its subtasks are, and its own weight is ignored.
- Weight is a whole number from 1 to 100 (default 1). Current is the weight of done leaves, total the weight of all leaves.
- Ticking a leaf is activity on that day, worth its weight: a plan of "2 tasks a day" counts weights. Unticking removes it again.
- A task marked "done before tracking" counts towards completion but is never activity.
- The total grows as tasks are added. A past day is judged against the tasks that existed by then, so adding work never creates missed days in the past.
- A task is **blocked** while anything it needs is unfinished. A subtask also waits for what its parent needs. A blocked task cannot be ticked, and needs that would deadlock are refused.
- The **suggested next task** is the first leaf that is neither done nor blocked, ordered by priority, then due date (none last), then the list order.

### Weighted milestones

- Weight is a whole number from 1 to 1000; each milestone is 0–100% complete.
- The percentage keeps two decimals, rounded down.
- Milestones record where a project stands, not daily activity, so a journey measured by them has no daily plan or streak.

### Nearly there

An active journey from 80% up to, but not including, 100% is highlighted.

### Focus sessions

- Elapsed time is now (or the moment of pausing) minus the start, minus earlier pauses. Nothing ticks in the database, so a timer survives any restart.
- A pomodoro or countdown never counts more than it was set for. A stopwatch is capped at 12 hours.
- A session ended at the pause, or when its time ran out, not when it was stopped. It counts on the day it ended.
- If its journey is measured in time (as its main or a second measure), finishing adds the whole minutes as an ordinary entry. Under a minute adds nothing. Correcting the session replaces that entry; deleting it removes it. An entry you undid or edited yourself is left alone.
- On other journeys a session is recorded as time spent and does not move progress or streaks.
- Time written in a journal entry is a note and is not added to anything.

## 4. Daily targets

- Every schedule version has `full_target` and `min_target`, with `0 < min_target ≤ full_target`.
- On the final stretch the effective targets are `min(target, remaining at start of day)`, so finishing the last 2 videos of a 3-a-day plan counts as a full day.
- A schedule change applies from today onward. Past days are judged by the version that was in force then.

## 5. Day status (per journey)

The first matching row wins.

| Status          | Condition                      | Effect on streak |
| --------------- | ------------------------------ | ---------------- |
| `PAUSED`        | journey paused that day        | none             |
| `REST`          | planned rest day               | none             |
| `EXCUSED`       | vacation or sick day           | none             |
| `NOT_SCHEDULED` | not a scheduled weekday        | none             |
| `MET_FULL`      | scheduled, credit ≥ full       | +1               |
| `MET_MIN`       | scheduled, credit ≥ minimum    | +1               |
| `PENDING`       | today, minimum not yet met     | none             |
| `FROZEN`        | missed, a freeze was used      | none             |
| `MISSED`        | scheduled, past, below minimum | resets to 0      |

- `PAUSED`, `REST`, `EXCUSED` and `NOT_SCHEDULED` never add to a streak, even if you worked. The work still counts toward totals and the heatmap.
- Dates before the journey's start date are ignored.
- A day before the journey had a daily plan is `NOT_SCHEDULED`, so adding a plan never creates missed days in the past.
- Days while a journey is an idea or planned are ignored.
- The day a journey is completed, archived or stopped counts if the minimum was met and is otherwise neutral. Later days are ignored.
- Once the target is reached there is nothing left to ask, so later days are `NOT_SCHEDULED`.
- A day moved away from is `REST`; the day moved to counts as scheduled.
- A rest, vacation or sick day set on one journey wins over one set for every journey.
- A day ends at midnight in your timezone. **An unfinished today never breaks a streak.**
- Pause, rest and vacation can be set for today and the future. Past ones cannot be changed.

### Stepping away

Pausing means "I'm putting this down". Days off mean "I'll be back". Only days off keep a streak through an absence.

- Pausing, stopping, archiving or marking a journey complete yourself takes effect **from tomorrow**: today is still judged. Doing it and undoing it before a whole day has passed changes nothing.
- Once a journey has been off for a whole day, **its own streak starts again from zero**, and so do the days counting towards its next freeze. Freezes already held are kept, and so is the best streak. A finished or stopped journey keeps showing its streak until it is started again.
- The global, perfect and weekly streaks across journeys are not reset.
- Reaching the target completes a journey from today, and asks nothing more of that day. Undoing that the same or the next day takes it back entirely, as if it had not happened. Extending a journey that has been complete for longer starts its streak again.
- Pauses made before this rule was added keep the old behaviour.

### Changing the plan or moving a session

- A change to the daily plan counts from tomorrow while today's session is still open, and from today otherwise. For "N times a week", it counts from next week until this week is met. A journey added today can be changed at once.
- A session can be moved **once**. Moving it back to its day undoes the move.

### Streak freezes

A freeze protects a missed day so the streak goes on. There are no free monthly ones: they are **earned** by being consistent, or bought (section 9).

| Freeze | Protects | Earned by | Earned ones held at most |
|---|---|---|---|
| Streak freeze | one journey's streak, one day | 3 days met in a row on that journey | 2 per journey |
| Day freeze | every streak, one whole day | 10 days in a row on the global streak | 2 |

- Used automatically, only on a missed day and only when there is a streak to protect. The journey's own earned freeze goes first, then a bought streak freeze, then a day freeze.
- One day freeze covers everything missed that day, and the global streak. If every missed journey was protected by its own freeze, the global streak is kept without one.
- A protected day keeps the streak but adds nothing to it, and starts the count towards the next freeze again.
- A bought freeze works from the day it is bought, never for a day already past.
- A bought streak freeze goes to whichever journey needs it first.
- Times-per-week journeys, perfect-day and weekly streaks have none.
- Which day used which freeze is derived from history, so recalculating gives the same answer.

### Two schedule modes

| Mode           | Example                 | Streak unit             |
| -------------- | ----------------------- | ----------------------- |
| Weekdays       | Mon–Fri, 3 videos       | scheduled days          |
| Times per week | gym 4× a week, any days | weeks meeting the count |

In times-per-week mode every day is eligible and no single day is `MISSED`: a day is `MET_FULL`, `MET_MIN`, or otherwise neutral. A week (Monday–Sunday by default) succeeds when enough days meet the minimum; the current week is pending until it does. The requirement is `times × available days ÷ 7`, rounded down, where vacation, sick, paused and not-yet-planned days are not available. A requirement of 0 makes the week neutral.

A journey's streak is counted in its current mode, from the day it last changed between the two modes.

## 6. Global and combined streaks

"Scheduled" below means weekday-mode journeys scheduled that date and not paused.

| Streak             | A day or week counts when                              | Neutral when                                               | Breaks when                                 |
| ------------------ | ------------------------------------------------------ | ---------------------------------------------------------- | ------------------------------------------- |
| Global             | **any** journey, of either mode, meets its minimum     | rest, vacation, sick; or nothing scheduled and nothing met | something was scheduled, none met, day over |
| Perfect day        | **every** scheduled journey meets its **full** target  | nothing scheduled, rest, vacation, sick                    | any falls short, day over                   |
| Weekly consistency | ≥ 80% of the week's scheduled journey-days met minimum | no scheduled journey-days                                  | below 80%, week over                        |

"Meaningful progress" is therefore defined as meeting at least one journey's minimum. Logging a tiny amount below every minimum does not count.

Longest streaks are recomputed from history. The current week counts towards weekly consistency once 80% of the whole week's journey-days are met. A **comeback** is meeting a minimum after 7 or more consecutive missed scheduled days (shown from M7).

### Today

- Completion is the average over planned journeys of `min(credit ÷ target, 1)`, shown once against full targets and once against minimums.
- **Start here** is the planned journey still below its minimum with the highest priority, then the longest streak at risk. If every minimum is met, the same order applies to journeys below their full target.

### Days off

Rest, vacation and sick days are booked as a **break**.

- One break a calendar month (the month it starts), of up to 4 days, for today or later.
- A longer break uses one "longer break" per extra 2 days (6 days uses one, 8 uses two).
- A second break in the same month uses one "extra break".
- A day that is already off cannot be booked again.
- Removing a break before any of it has passed gives back the month's break and what it used.

## 7. Forecasting

- **Pace** = credit over the last 28 days ÷ scheduled days in that window (excluding rest, excused and paused days).
- **Predicted date** = walk forward through scheduled weekdays until `remaining / pace` days are used.
- For times-per-week journeys, pace and required pace are calculated per week.
- **Required pace** = `remaining ÷ scheduled days left up to the deadline`.
- **Behind schedule** = predicted date is after the deadline.
- With fewer than 3 active days, or zero pace, show "Not enough data yet" instead of a date.
- **Consistency rate** = days meeting minimum ÷ scheduled days (last 30, excluding neutral days).
- **Neglected** = active, and no credit for at least 5 days that included 2 or more scheduled days.
- A journey with a target but no daily plan is forecast as if every day were scheduled. The window is shorter for a journey younger than 28 days.
- There is no forecast for a finished journey, one without a target, or one measured by milestones.

### Reports

A report covers a day, a week (from the user's week start), a month or a year, and is compared with the one before. **Time spent** = minutes logged on time journeys + minutes of focus sessions that added no entry, so nothing is counted twice.

### Reminders

A reminder is raised when a screen or the desktop app asks, and only for what is true at that moment. Times are in the user's timezone.

| Kind | When | At most |
|---|---|---|
| Morning plan | from the chosen time, if something is planned | once a day |
| A journey's own | from its time on its days, if today's target is not met | once a day |
| Streak protection | from the chosen time, streak of 2 or more and nothing done today | once a day |
| Evening summary | from the chosen time, if something was planned | once a day |
| Deadline | 7, 3, 1 and 0 days before | once each |
| Nearly there | a journey at 80% or more | once a journey |
| Left alone | no work for the chosen number of days | once a week a journey |
| Weekly review | first day of the week | once a week |
| Monthly review | first day of the month | once a month |

A timed reminder is raised only within 3 hours of its time, so opening the app at night does not produce the morning's. None is raised or shown during quiet hours, on a day off (deadlines and reviews excepted), or beyond the daily limit.

## 8. Heatmap intensity

A journey with no daily plan has level 2 on any day with work, and counts as 0.5 in the global ratio. Scheduled journeys in the ratio are the weekday-mode ones.

Different units are compared as a ratio of each journey's own target: `r = min(credit / full_target, 1.5)`.

Global ratio = `Σ r ÷ max(number of scheduled journeys, 1)`.

| Level | Single journey | Global       |
| ----- | -------------- | ------------ |
| 0     | no credit      | no credit    |
| 1     | below minimum  | ratio < 0.34 |
| 2     | minimum met    | 0.34 – 0.66  |
| 3     | full met       | 0.67 – 0.99  |
| 4     | ≥ 150% of full | ≥ 1.0        |

Rest days and milestones are drawn as markers on top of the level, not as colours.

## 9. XP, levels and the shop

**A day earns at most 100 XP**, from all sources together. What goes over is taken off with one "daily limit" row for that date.

| Source                        | XP            | Limit that prevents farming                   |
| ----------------------------- | ------------- | --------------------------------------------- |
| Daily minimum                 | 10            | once per journey per date                     |
| Daily full goal               | +15 (25 total)| once per journey per date                     |
| Focus session ≥ 25 minutes    | 15            | 4 per date                                    |
| Journal entry ≥ 50 characters | 10            | once per date                                 |
| Milestone                     | 50            | once per milestone                            |
| Journey completion            | 100           | once per journey                              |
| 30-day streak                 | 100           | once per journey per streak                   |

- Daily-goal XP is given on scheduled days only. For times-per-week journeys it is given for at most that many days each week.
- XP is a ledger keyed by source, for example `daily_min:{journey}:{date}`.
- After any change the server compares what **should** be awarded with what **is** recorded, and appends the difference. Toggling or re-saving therefore never adds XP twice; removing an entry takes it back with a reversing row.
- Total XP needed to reach level `L` is `50 × L × (L − 1)` → level 2 at 100, 3 at 300, 4 at 600, 10 at 4500.
- Turning gamification off hides it; the ledger keeps running so nothing is lost if you turn it on again.
- The comparison is made when your progress page or a notification is read, against everything recorded. Deleting a journey takes back the points it earned.
- A journey with no daily plan earns no daily points, only for being finished.
- The 30-day streak bonus counts days, so journeys planned as "N times a week" do not earn it.
- A journal entry's characters are those of all its text fields together.

### Shop

| Item          | XP   | What it does                                  | At best |
| ------------- | ---- | --------------------------------------------- | ------- |
| Streak freeze | 200  | protects one missed day of one journey        | 2 days  |
| Day freeze    | 600  | protects everything for one day               | 6 days  |
| Longer break  | 700  | 2 more days on one break                      | a week  |
| Extra break   | 2000 | one more break in a month                     | 20 days |

"At best" is the fewest days of earning needed at the daily limit. **Balance** = all points earned − what was bought. Buying never lowers your level. Buying needs the server.

### Achievements

Achievements are fixed counts in `momentum_domain::achievements` (days worked, best streaks, journeys and milestones finished, hours of focus, journal entries, level). One that stops being true is taken back.

## 10. Recalculation

Any change to events, schedules, rest days or pauses recomputes the affected journey from the earliest changed date, inside the same database transaction, then the global figures and XP. A few years of daily events is only thousands of rows, so correctness comes before incremental tricks. Cached results can always be rebuilt from the source tables.

## 11. Timezones

- Default `Asia/Kolkata`, configurable.
- Changing timezone affects new events and "today" only. Past events keep their local date, so travelling cannot rewrite your history.
- Flying west can repeat a date and flying east can skip one. A skipped date caused by a timezone change should be neutral. **Not built yet:** it is treated like any other day, so set a rest day or use a freeze.
