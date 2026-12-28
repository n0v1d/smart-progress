//! The views built from every journey at once (today, dashboard, heatmap, one
//! day), and days off. The rules themselves are in `momentum_domain`.

use axum::http::StatusCode;
use chrono::{DateTime, Days, NaiveDate, Utc};
use momentum_domain::{
    Decimal,
    breaks::{self, Refused},
    days::{self, Day, DayStatus, Exception},
    schedule::Mode,
    streaks,
};
use serde::Serialize;
use serde_json::json;
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::days::{self as store, ExceptionRow},
    error::ApiError,
    extract::Operation,
    services::{
        journeys::{self, Journey, Streak, amount},
        judge::{Judged, Judgement, judge},
        write::{Begin, Saved, Write},
    },
};

/// Days off of one kind in a row.
#[derive(Debug, Serialize, ToSchema)]
pub struct DayOff {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// `rest`, `vacation`, `sick` or `extra` (a session moved here).
    pub kind: String,
    /// Empty when it applies to every journey.
    pub journey_id: Option<Uuid>,
    pub journey_name: Option<String>,
    /// For a moved session, the day it came from.
    pub moved_from: Option<NaiveDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TodayItem {
    /// `priority`, `scheduled`, `optional` or `done`.
    pub group: String,
    pub journey: Journey,
}

/// What can still be booked as days off.
#[derive(Debug, Serialize, ToSchema)]
pub struct Allowance {
    /// Breaks that can still start this month, bought ones included.
    pub breaks_left: u32,
    /// The longest a break can be now.
    pub most_days: u32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TodayView {
    pub date: NaiveDate,
    /// Set when today is off for every journey.
    pub day_off: Option<String>,
    /// The journey to begin with.
    pub start_here: Option<Uuid>,
    pub items: Vec<TodayItem>,
    /// How much of today's plan is done, in percent. Empty with nothing planned.
    pub completion_full: Option<u32>,
    pub completion_min: Option<u32>,
    pub planned: u32,
    pub met_min: u32,
    pub met_full: u32,
    pub global_streak: Streak,
    /// Day freezes held, and days in a row towards the next.
    pub day_freezes: u32,
    pub toward_day_freeze: u32,
    pub allowance: Allowance,
    /// Days off from today onwards.
    pub upcoming: Vec<DayOff>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WeekStats {
    /// Planned journey-days so far this week, and how many met their minimum.
    pub planned: u32,
    pub met: u32,
    pub entries: u32,
    pub minutes: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Deadline {
    pub id: Uuid,
    pub name: String,
    pub deadline: NaiveDate,
    /// Negative once it has passed.
    pub days_left: i64,
    pub percent: Option<i32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Named {
    pub id: Uuid,
    pub name: String,
}

/// What to do next in one active journey.
#[derive(Debug, Serialize, ToSchema)]
pub struct NextAction {
    pub id: Uuid,
    pub name: String,
    pub step: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Dashboard {
    pub date: NaiveDate,
    pub global_streak: Streak,
    pub perfect_streak: Streak,
    pub weekly_streak: Streak,
    /// Day freezes held, and days in a row towards the next.
    pub day_freezes: u32,
    pub toward_day_freeze: u32,
    pub completion_full: Option<u32>,
    pub planned: u32,
    pub met_min: u32,
    pub week: WeekStats,
    /// The journey last worked on.
    pub continue_journey: Option<Journey>,
    pub deadlines: Vec<Deadline>,
    /// Finished in the last 30 days.
    pub completed: Vec<Named>,
    pub neglected: Vec<Named>,
    /// Active and at least 80 percent done.
    pub nearly_done: Vec<Named>,
    pub next_actions: Vec<NextAction>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HeatCell {
    pub date: NaiveDate,
    /// 0 (nothing) to 4.
    pub level: u8,
    /// `rest`, `excused`, `frozen`, `missed`, `paused` or `milestone`.
    pub mark: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Heatmap {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Only the days with work or a mark.
    pub days: Vec<HeatCell>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayEntry {
    pub id: Uuid,
    pub kind: String,
    pub amount: String,
    pub method: String,
    pub unit_label: String,
    pub note: String,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayJourney {
    pub id: Uuid,
    pub name: String,
    pub icon: String,
    pub accent: String,
    pub method: String,
    pub unit_label: String,
    /// `met_full`, `met_min`, `pending`, `missed`, `frozen`, `rest`, `excused`,
    /// `paused` or `not_scheduled`.
    pub status: String,
    pub credit: String,
    pub full_target: Option<String>,
    pub min_target: Option<String>,
    /// A day off set on this journey alone.
    pub off: Option<String>,
    pub entries: Vec<DayEntry>,
    /// Tasks ticked on this day.
    pub tasks: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DayView {
    pub date: NaiveDate,
    /// Set when the day is off for every journey.
    pub day_off: Option<String>,
    /// Time spent, from journeys and measures that track it.
    pub minutes: String,
    pub journeys: Vec<DayJourney>,
}

fn streak(value: streaks::Streak, unit: &'static str) -> Streak {
    Streak {
        current: value.current,
        best: value.best,
        unit,
        // Held by journeys, not by these.
        freezes: 0,
        toward_freeze: 0,
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Each journey's day, as far as today's plan is concerned.
fn today_days(judgement: &Judgement) -> Vec<(&Judged, Day)> {
    judgement
        .journeys
        .iter()
        .map(|j| {
            let day = j
                .timeline(&judgement.everyone)
                .day(judgement.today, judgement.today);
            (j, day)
        })
        .collect()
}

struct Plan {
    planned: u32,
    met_min: u32,
    met_full: u32,
    completion_full: Option<u32>,
    completion_min: Option<u32>,
}

fn plan_of(today: &[(&Judged, Day)]) -> Plan {
    let planned: Vec<&Day> = today
        .iter()
        .filter(|(_, day)| day.planned())
        .map(|(_, day)| day)
        .collect();
    let share = |pick: fn((Decimal, Decimal)) -> Decimal| {
        let items: Vec<_> = planned
            .iter()
            .filter_map(|day| Some((day.credit, pick(day.targets?))))
            .collect();
        days::completion(&items)
    };
    let (total, met_min, met_full) = days::tally(planned.iter().copied());
    Plan {
        planned: total,
        met_min,
        met_full,
        completion_full: share(|(full, _)| full),
        completion_min: share(|(_, min)| min),
    }
}

/// Days off merged into ranges, from `since` onwards.
fn ranges(rows: &[ExceptionRow], judgement: &Judgement, since: NaiveDate) -> Vec<DayOff> {
    // The "rest" left behind by a moved session is told by the move itself.
    let moved: Vec<_> = rows
        .iter()
        .filter_map(|r| Some((r.journey_id, r.moved_from?)))
        .collect();
    let mut rows: Vec<&ExceptionRow> = rows
        .iter()
        .filter(|r| r.local_date >= since)
        .filter(|r| !(r.kind == "rest" && moved.contains(&(r.journey_id, r.local_date))))
        .collect();
    rows.sort_by_key(|r| (r.journey_id, r.kind.clone(), r.local_date));

    let mut out: Vec<DayOff> = Vec::new();
    for row in rows {
        let name = row.journey_id.and_then(|id| {
            judgement
                .journeys
                .iter()
                .find(|j| j.row.id == id)
                .map(|j| j.row.name.clone())
        });
        // Belonging to a deleted journey.
        if row.journey_id.is_some() && name.is_none() {
            continue;
        }
        match out.last_mut() {
            Some(last)
                if last.journey_id == row.journey_id
                    && last.kind == row.kind
                    && last.moved_from.is_none()
                    && row.moved_from.is_none()
                    && last.to.succ_opt() == Some(row.local_date) =>
            {
                last.to = row.local_date;
            }
            _ => out.push(DayOff {
                from: row.local_date,
                to: row.local_date,
                kind: row.kind.clone(),
                journey_id: row.journey_id,
                journey_name: name,
                moved_from: row.moved_from,
            }),
        }
    }
    out.sort_by_key(|d| d.from);
    out
}

fn priority_rank(priority: &str) -> u8 {
    match priority {
        "high" => 0,
        "normal" => 1,
        _ => 2,
    }
}

fn start_here(today: &[(&Judged, Day)]) -> Option<Uuid> {
    let candidates: Vec<_> = today
        .iter()
        .map(|(j, day)| {
            (
                day.status,
                priority_rank(&j.row.priority),
                j.streak.map_or(0, |s| s.streak.current),
            )
        })
        .collect();
    days::start_here(&candidates).map(|index| today[index].0.row.id)
}

pub async fn today(pool: &PgPool, user_id: Uuid) -> Result<TodayView, ApiError> {
    let mut db = pool.acquire().await?;
    let judgement = judge(&mut db, user_id, None).await?;
    let views = journeys::views(&mut db, user_id, None, &judgement).await?;
    let exceptions = store::exceptions(&mut db, user_id).await?;
    let days = today_days(&judgement);
    let plan = plan_of(&days);
    let overall = judgement.overall.clone();
    let held = store::held(&mut db, user_id).await?;
    let booked = store::booked_in_month(&mut db, user_id, judgement.today).await?;

    let items = views
        .into_iter()
        .zip(&days)
        .filter(|(journey, (_, day))| journey.status == "active" || day.planned())
        .map(|(journey, (_, day))| {
            let group = match day.status {
                DayStatus::MetFull => "done",
                _ if !day.planned() => "optional",
                _ if journey.priority == "high" => "priority",
                _ => "scheduled",
            };
            TodayItem {
                group: group.into(),
                journey,
            }
        })
        .collect();

    Ok(TodayView {
        date: judgement.today,
        day_off: judgement
            .everyone
            .get(&judgement.today)
            .map(|e| e.name().into()),
        start_here: start_here(&days),
        items,
        completion_full: plan.completion_full,
        completion_min: plan.completion_min,
        planned: plan.planned,
        met_min: plan.met_min,
        met_full: plan.met_full,
        global_streak: streak(overall.global, "days"),
        day_freezes: overall.day_freezes,
        toward_day_freeze: overall.toward_day_freeze,
        allowance: Allowance {
            breaks_left: breaks::A_MONTH.saturating_sub(booked) + held.extra,
            most_days: breaks::DAYS + held.longer * breaks::EXTENSION,
        },
        upcoming: ranges(&exceptions, &judgement, judgement.today),
    })
}

fn week_stats(judgement: &Judgement) -> WeekStats {
    let start = streaks::week_of(
        judgement.today,
        u32::try_from(judgement.user.week_start).unwrap_or(1),
    );
    let in_week = |date: NaiveDate| date >= start && date <= judgement.today;
    let (planned, met, _) = days::tally(
        judgement
            .journeys
            .iter()
            .flat_map(|j| &j.days)
            .filter(|d| in_week(d.date) && d.fixed()),
    );
    let entries = judgement
        .entries
        .iter()
        .filter(|e| e.voided_at.is_none() && in_week(e.local_date))
        .count();
    let minutes: Decimal = start
        .iter_days()
        .take_while(|&d| d <= judgement.today)
        .map(|date| minutes_on(judgement, date))
        .sum();
    WeekStats {
        planned,
        met,
        entries: count(entries),
        minutes: amount(minutes),
    }
}

/// Time logged on a day, from every measure that counts time.
fn minutes_on(judgement: &Judgement, date: NaiveDate) -> Decimal {
    judgement
        .entries
        .iter()
        .filter(|e| e.local_date == date && e.voided_at.is_none() && e.kind == "add")
        .filter(|e| judgement.time_metrics.contains(&e.metric_id))
        .map(|e| e.amount)
        .sum()
}

pub async fn dashboard(pool: &PgPool, user_id: Uuid) -> Result<Dashboard, ApiError> {
    let mut db = pool.acquire().await?;
    let judgement = judge(&mut db, user_id, None).await?;
    let views = journeys::views(&mut db, user_id, None, &judgement).await?;
    let today = judgement.today;
    let plan = plan_of(&today_days(&judgement));
    let overall = judgement.overall.clone();
    let week = week_stats(&judgement);
    let zone = journeys::timezone(&judgement.user.timezone)?;

    // Still open, and last worked on.
    let entered = judgement
        .entries
        .iter()
        .filter(|e| e.voided_at.is_none())
        .map(|e| (e.occurred_at, e.journey_id));
    let ticked = judgement
        .tasks
        .iter()
        .filter(|t| t.completed_on.is_some())
        .filter_map(|t| Some((t.completed_at?, t.journey_id)));
    let last = entered
        .chain(ticked)
        .filter(|(_, journey)| {
            views
                .iter()
                .any(|j| j.id == *journey && j.status == "active")
        })
        .max_by_key(|(at, _)| *at)
        .map(|(_, journey)| journey);

    let month = today - Days::new(30);
    let mut deadlines: Vec<Deadline> = views
        .iter()
        .filter(|j| j.status == "active" || j.status == "paused")
        .filter_map(|j| {
            let deadline = j.deadline?;
            let days_left = (deadline - today).num_days();
            (days_left <= 30).then(|| Deadline {
                id: j.id,
                name: j.name.clone(),
                deadline,
                days_left,
                percent: j.metric.percent,
            })
        })
        .collect();
    deadlines.sort_by_key(|d| d.deadline);
    let named = |pick: &dyn Fn(&Journey) -> bool| {
        views
            .iter()
            .filter(|j| pick(j))
            .map(|j| Named {
                id: j.id,
                name: j.name.clone(),
            })
            .collect::<Vec<_>>()
    };
    let completed = named(&|j| {
        j.completed_at
            .is_some_and(|at| at.with_timezone(&zone).date_naive() > month)
    });
    let neglected = named(&|j| j.neglected);
    let nearly_done = named(&|j| j.nearly_done);
    // What was written down wins over what the task list suggests.
    let next_actions = views
        .iter()
        .filter(|j| j.status == "active")
        .filter_map(|j| {
            let step = Some(j.next_action.clone())
                .filter(|step| !step.is_empty())
                .or_else(|| j.next_task.as_ref().map(|t| t.title.clone()))?;
            Some(NextAction {
                id: j.id,
                name: j.name.clone(),
                step,
            })
        })
        .collect();

    Ok(Dashboard {
        date: today,
        global_streak: streak(overall.global, "days"),
        perfect_streak: streak(overall.perfect, "days"),
        weekly_streak: streak(overall.weekly, "weeks"),
        day_freezes: overall.day_freezes,
        toward_day_freeze: overall.toward_day_freeze,
        completion_full: plan.completion_full,
        planned: plan.planned,
        met_min: plan.met_min,
        week,
        continue_journey: views.into_iter().find(|j| Some(j.id) == last),
        deadlines,
        completed,
        neglected,
        nearly_done,
        next_actions,
    })
}

fn mark_for(status: DayStatus) -> Option<&'static str> {
    matches!(
        status,
        DayStatus::Rest
            | DayStatus::Excused
            | DayStatus::Frozen
            | DayStatus::Missed
            | DayStatus::Paused
    )
    .then(|| status.name())
}

pub struct HeatmapRequest {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub journey_id: Option<Uuid>,
    pub category: Option<String>,
}

pub async fn heatmap(
    pool: &PgPool,
    user_id: Uuid,
    request: HeatmapRequest,
) -> Result<Heatmap, ApiError> {
    let mut db = pool.acquire().await?;
    let mut judgement = judge(&mut db, user_id, request.journey_id).await?;
    if request.journey_id.is_some() && judgement.journeys.is_empty() {
        return Err(ApiError::NotFound);
    }
    let to = request.to.unwrap_or(judgement.today).min(judgement.today);
    let from = request.from.unwrap_or(to - Days::new(370));
    if from > to || (to - from).num_days() > 400 {
        return Err(ApiError::field("from", "Choose at most 400 days."));
    }
    if let Some(category) = &request.category {
        let wanted = category.to_lowercase();
        judgement.journeys.retain(|j| {
            j.row
                .category
                .as_ref()
                .is_some_and(|c| c.to_lowercase() == wanted)
        });
    }
    // The global streak's frozen days only mean something across everything.
    let frozen = if request.journey_id.is_none() && request.category.is_none() {
        judgement.overall.clone().frozen
    } else {
        Vec::new()
    };

    // Days a milestone was reached are worth seeing over anything else.
    let zone = journeys::timezone(&judgement.user.timezone)?;
    let shown: Vec<Uuid> = judgement.journeys.iter().map(|j| j.row.id).collect();
    let reached: Vec<NaiveDate> =
        crate::db::projects::milestones(&mut db, user_id, request.journey_id)
            .await?
            .iter()
            .filter(|m| shown.contains(&m.journey_id))
            .filter_map(|m| Some(m.completed_at?.with_timezone(&zone).date_naive()))
            .collect();

    let cells = from
        .iter_days()
        .take_while(|&d| d <= to)
        .filter_map(|date| {
            let (level, mark) = if request.journey_id.is_some() {
                let day = judgement.journeys.first()?.day(date)?;
                (days::level(day), mark_for(day.status))
            } else {
                let level =
                    days::global_level(judgement.journeys.iter().filter_map(|j| j.day(date)));
                let mark = match judgement.everyone.get(&date) {
                    Some(Exception::Rest) => Some("rest"),
                    Some(_) => Some("excused"),
                    None => frozen.binary_search(&date).is_ok().then_some("frozen"),
                };
                (level, mark)
            };
            let mark = if reached.contains(&date) {
                Some("milestone")
            } else {
                mark
            };
            (level > 0 || mark.is_some()).then(|| HeatCell {
                date,
                level,
                mark: mark.map(str::to_owned),
            })
        })
        .collect();

    Ok(Heatmap {
        from,
        to,
        days: cells,
    })
}

pub async fn day(pool: &PgPool, user_id: Uuid, date: NaiveDate) -> Result<DayView, ApiError> {
    let mut db = pool.acquire().await?;
    let judgement = judge(&mut db, user_id, None).await?;
    let metrics = crate::db::journeys::metrics(&mut db, user_id, None).await?;

    let journeys = judgement
        .journeys
        .iter()
        .filter_map(|j| {
            // Frozen days were marked on the judged list; other dates are worked
            // out on the spot.
            let timeline = j.timeline(&judgement.everyone);
            let day = j
                .day(date)
                .copied()
                .unwrap_or_else(|| timeline.day(date, judgement.today));
            let mut entries: Vec<_> = judgement
                .entries
                .iter()
                .filter(|e| {
                    e.journey_id == j.row.id && e.local_date == date && e.voided_at.is_none()
                })
                .filter_map(|e| {
                    let metric = metrics.iter().find(|m| m.id == e.metric_id)?;
                    Some((
                        (e.occurred_at, e.sequence),
                        DayEntry {
                            id: e.id,
                            kind: e.kind.clone(),
                            amount: amount(e.amount),
                            method: metric.method.clone(),
                            unit_label: metric.unit_label.clone(),
                            note: e.note.clone(),
                            occurred_at: e.occurred_at,
                        },
                    ))
                })
                .collect();
            entries.sort_by_key(|(order, _)| *order);
            let off = j.own.get(&date).map(|e| e.name().to_owned());
            let ticked: Vec<String> = judgement
                .tasks
                .iter()
                .filter(|t| t.journey_id == j.row.id && t.completed_on == Some(date))
                .map(|t| t.title.clone())
                .collect();
            if entries.is_empty() && ticked.is_empty() && !day.planned() && off.is_none() {
                return None;
            }
            Some(DayJourney {
                id: j.row.id,
                name: j.row.name.clone(),
                icon: j.row.icon.clone(),
                accent: j.row.accent.clone(),
                method: j.primary.method.clone(),
                unit_label: j.primary.unit_label.clone(),
                status: day.status.name().into(),
                credit: amount(day.credit),
                full_target: day.targets.map(|(full, _)| amount(full)),
                min_target: day.targets.map(|(_, min)| amount(min)),
                off,
                entries: entries.into_iter().map(|(_, entry)| entry).collect(),
                tasks: ticked,
            })
        })
        .collect();

    Ok(DayView {
        date,
        day_off: judgement.everyone.get(&date).map(|e| e.name().into()),
        minutes: amount(minutes_on(&judgement, date)),
        journeys,
    })
}

/// The days of a request, checked against what may be changed.
fn span(from: NaiveDate, to: NaiveDate, today: NaiveDate) -> Result<Vec<NaiveDate>, ApiError> {
    if to < from {
        return Err(ApiError::field("to", "The end is before the start."));
    }
    if (to - from).num_days() > 61 {
        return Err(ApiError::field("to", "Choose at most two months."));
    }
    if from < today - Days::new(365) || to > today + Days::new(365) {
        return Err(ApiError::field("from", "Choose a day within a year."));
    }
    Ok(from.iter_days().take_while(|&d| d <= to).collect())
}

/// Refuses a journey that is not this user's.
async fn owned(write: &mut Write<'_>, journey_id: Option<Uuid>) -> Result<(), ApiError> {
    if let Some(id) = journey_id {
        journeys::one(&mut write.tx, write.user_id, id).await?;
    }
    Ok(())
}

pub struct SetDays {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub kind: Exception,
    pub journey_id: Option<Uuid>,
}

/// Books a break. There is one free each month, of a few days.
pub async fn set_days(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    request: SetDays,
) -> Result<Saved, ApiError> {
    if request.kind == Exception::Extra {
        return Err(ApiError::field("kind", "Choose rest, vacation or sick."));
    }
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    owned(&mut write, request.journey_id).await?;
    let today = journeys::today(&mut write.tx, user_id).await?;
    if request.from < today {
        return Err(ApiError::field("from", "Days off start today or later."));
    }
    let dates = span(request.from, request.to, today)?;
    let taken = store::exceptions(&mut write.tx, user_id)
        .await?
        .iter()
        .any(|e| {
            dates.contains(&e.local_date)
                && (e.journey_id.is_none() || e.journey_id == request.journey_id)
        });
    if taken {
        return Err(ApiError::field("from", "One of those days is already off."));
    }
    let held = store::held(&mut write.tx, user_id).await?;
    let booked = store::booked_in_month(&mut write.tx, user_id, request.from).await?;
    let days = u32::try_from(dates.len()).unwrap_or(u32::MAX);
    let uses = breaks::book(days, booked, held).map_err(|refused| match refused {
        Refused::NoBreakLeft => ApiError::field(
            "from",
            "This month's break is used. The shop has extra ones.",
        ),
        Refused::TooLong { most } if most == breaks::DAYS => {
            ApiError::field("to", "A break is up to 4 days. The shop has longer ones.")
        }
        Refused::TooLong { .. } => {
            ApiError::field("to", "That is longer than your longer-break items allow.")
        }
    })?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO breaks (user_id, from_date, longer_used, extra_used, change_seq)
         VALUES ($1, $2, $3, $4, $5) RETURNING id",
    )
    .bind(user_id)
    .bind(request.from)
    .bind(i16::try_from(uses.longer).unwrap_or(0))
    .bind(uses.extra)
    .bind(write.seq)
    .fetch_one(&mut *write.tx)
    .await?;
    for date in dates {
        store::set(
            &mut write.tx,
            user_id,
            request.journey_id,
            date,
            request.kind.name(),
            None,
            Some(id),
            write.seq,
        )
        .await?;
    }
    write.finish(StatusCode::NO_CONTENT, &json!(null)).await
}

pub async fn clear_days(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    journey_id: Option<Uuid>,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    owned(&mut write, journey_id).await?;
    let today = journeys::today(&mut write.tx, user_id).await?;
    span(from, to, today)?;
    store::clear(&mut write.tx, user_id, journey_id, from, to, today).await?;
    write.finish(StatusCode::NO_CONTENT, &json!(null)).await
}

/// Moves one session of a fixed-weekday plan to another day.
pub async fn reschedule(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    journey_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    let judgement = judge(&mut write.tx, user_id, Some(journey_id)).await?;
    let journey = judgement.journeys.first().ok_or(ApiError::NotFound)?;
    let today = judgement.today;
    let timeline = journey.timeline(&judgement.everyone);
    let fixed = matches!(
        timeline.plan(today).map(|p| p.mode),
        Some(Mode::Weekdays(_))
    );
    if journey.row.status != "active" || !fixed {
        return Err(ApiError::field(
            "from",
            "Only an active plan on set days can be moved.",
        ));
    }
    if from < today || !timeline.day(from, today).planned() {
        return Err(ApiError::field("from", "Nothing is planned on that day."));
    }
    if to < today || to == from || to > today + Days::new(60) {
        return Err(ApiError::field(
            "to",
            "Choose another day in the next weeks.",
        ));
    }
    if timeline.day(to, today).planned() {
        return Err(ApiError::field("to", "That day already has a session."));
    }

    // Moving a moved session keeps the day it first came from.
    let exceptions = store::exceptions(&mut write.tx, user_id).await?;
    let earlier = exceptions
        .iter()
        .find(|e| e.journey_id == Some(journey_id) && e.local_date == from)
        .and_then(|e| e.moved_from);
    if earlier.is_some_and(|origin| origin != to) {
        return Err(ApiError::field(
            "to",
            "This session has already been moved once. It can only go back.",
        ));
    }
    if earlier.is_some() {
        sqlx::query(
            "DELETE FROM day_exceptions
             WHERE user_id = $1 AND journey_id = $2 AND local_date = $3",
        )
        .bind(user_id)
        .bind(journey_id)
        .bind(from)
        .execute(&mut *write.tx)
        .await?;
    }
    let origin = earlier.unwrap_or(from);
    let id = Some(journey_id);
    if earlier.is_none() {
        store::set(
            &mut write.tx,
            user_id,
            id,
            from,
            "rest",
            None,
            None,
            write.seq,
        )
        .await?;
    }
    if to == origin {
        // Back where it started: the move is simply undone.
        store::clear(&mut write.tx, user_id, id, origin, origin, today).await?;
    } else {
        store::set(
            &mut write.tx,
            user_id,
            id,
            to,
            "extra",
            Some(origin),
            None,
            write.seq,
        )
        .await?;
    }
    write.finish(StatusCode::NO_CONTENT, &json!(null)).await
}
