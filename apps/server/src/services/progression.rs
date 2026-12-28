//! Points, levels, achievements and the shop. What should have been
//! awarded is worked out from the records; the difference from the ledger is
//! appended. The rules are in `momentum_domain`.

use std::collections::{BTreeMap, HashMap};

use axum::http::StatusCode;
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use momentum_domain::{achievements, shop::Item, streaks, xp};
use serde::Serialize;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    db::{days, projects as store},
    error::ApiError,
    extract::Operation,
    services::{
        journeys::timezone,
        judge::{Judgement, judge},
        write::{Begin, Saved, Write},
    },
};

#[derive(Debug, Serialize, ToSchema)]
pub struct AchievementView {
    pub code: String,
    pub title: String,
    pub description: String,
    pub current: u64,
    pub target: u64,
    pub unlocked_at: Option<DateTime<Utc>>,
}

/// A personal best.
#[derive(Debug, Serialize, ToSchema)]
pub struct Record {
    pub label: String,
    pub value: String,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct XpRow {
    pub id: Uuid,
    pub title: String,
    pub amount: i32,
    pub local_date: NaiveDate,
}

/// Something the shop sells.
#[derive(Debug, Serialize, ToSchema)]
pub struct ShopItem {
    /// `streak_freeze`, `day_freeze`, `longer_break` or `extra_break`.
    pub code: String,
    pub title: String,
    pub description: String,
    pub price: i64,
    /// Bought and not yet used.
    pub held: u32,
}

/// One journey's earned streak freezes.
#[derive(Debug, Serialize, ToSchema)]
pub struct JourneyFreezes {
    pub journey_id: Uuid,
    pub name: String,
    pub held: u32,
    /// Days in a row towards the next one.
    pub toward: u32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Freezes {
    /// Day freezes held, earned and bought.
    pub day: u32,
    pub toward_day: u32,
    pub day_every: u32,
    pub streak_every: u32,
    pub journeys: Vec<JourneyFreezes>,
}

/// Something earned that has not been celebrated yet.
#[derive(Debug, Serialize, ToSchema)]
pub struct News {
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Progression {
    /// Off hides all of this; points are still counted.
    pub enabled: bool,
    pub level: u32,
    pub xp: i64,
    /// Points within this level, and how many the level spans.
    pub xp_into_level: i64,
    pub xp_for_level: i64,
    pub today_xp: i64,
    /// Points not yet spent in the shop.
    pub balance: i64,
    /// The most one day can earn.
    pub daily_limit: i64,
    pub shop: Vec<ShopItem>,
    pub freezes: Freezes,
    pub news: Vec<News>,
    pub achievements: Vec<AchievementView>,
    pub records: Vec<Record>,
    /// Newest first, at most 60.
    pub history: Vec<XpRow>,
}

#[derive(sqlx::FromRow)]
struct Entry {
    local_date: NaiveDate,
}

/// Everything that should be in the ledger, by key.
async fn should_have(
    db: &mut PgConnection,
    user_id: Uuid,
    judgement: &Judgement,
    zone: Tz,
) -> Result<BTreeMap<String, xp::Award>, ApiError> {
    let week_start = u32::try_from(judgement.user.week_start).unwrap_or(1);
    let day = |at: DateTime<Utc>| at.with_timezone(&zone).date_naive();
    let mut awards = Vec::new();
    for journey in &judgement.journeys {
        let id = journey.row.id.to_string();
        awards.extend(xp::journey(
            &id,
            &journey.row.name,
            &journey.days,
            week_start,
        ));
        if let Some(at) = journey.row.completed_at {
            awards.push(xp::completion(&id, &journey.row.name, day(at)));
        }
    }
    let names: HashMap<Uuid, &str> = judgement
        .journeys
        .iter()
        .map(|j| (j.row.id, j.row.name.as_str()))
        .collect();
    for milestone in store::milestones(&mut *db, user_id, None).await? {
        if let (Some(at), Some(name)) = (milestone.completed_at, names.get(&milestone.journey_id)) {
            awards.push(xp::milestone(
                &milestone.id.to_string(),
                name,
                &milestone.title,
                day(at),
            ));
        }
    }
    let sessions: Vec<Entry> = sqlx::query_as(
        "SELECT local_date FROM focus_sessions
         WHERE user_id = $1 AND deleted_at IS NULL AND duration_s >= $2",
    )
    .bind(user_id)
    .bind(xp::FOCUS_SECONDS)
    .fetch_all(&mut *db)
    .await?;
    awards.extend(xp::focus(
        &sessions.iter().map(|e| e.local_date).collect::<Vec<_>>(),
    ));
    let entries: Vec<Entry> = sqlx::query_as(
        "SELECT local_date FROM journal_entries
         WHERE user_id = $1 AND deleted_at IS NULL
           AND char_length(completed || learned || problems || solutions || body) >= $2",
    )
    .bind(user_id)
    .bind(xp::JOURNAL_CHARACTERS)
    .fetch_all(&mut *db)
    .await?;
    awards.extend(xp::journal(
        &entries.iter().map(|e| e.local_date).collect::<Vec<_>>(),
    ));
    Ok(xp::limited(awards)
        .into_iter()
        .map(|a| (a.key.clone(), a))
        .collect())
}

/// Appends whatever makes the ledger match the awards. Running it twice adds
/// nothing the second time.
async fn settle(
    db: &mut PgConnection,
    user_id: Uuid,
    should: &BTreeMap<String, xp::Award>,
) -> Result<(), ApiError> {
    let recorded: Vec<(String, i64, Option<String>, NaiveDate)> = sqlx::query_as(
        "SELECT source_key, SUM(amount)::bigint,
                (array_agg(title ORDER BY created_at) FILTER (WHERE amount > 0))[1],
                MAX(local_date)
         FROM xp_transactions WHERE user_id = $1 GROUP BY source_key",
    )
    .bind(user_id)
    .fetch_all(&mut *db)
    .await?;
    let mut changes: Vec<(&str, i64, String, NaiveDate)> = Vec::new();
    let mut seen = HashMap::new();
    for (key, sum, title, date) in &recorded {
        seen.insert(key.as_str(), *sum);
        if !should.contains_key(key) && *sum != 0 {
            let title = title.as_ref().map_or_else(
                || "Daily limit lifted".into(),
                |t| format!("Taken back: {t}"),
            );
            changes.push((key, -sum, title, *date));
        }
    }
    for (key, award) in should {
        let difference = award.amount - seen.get(key.as_str()).copied().unwrap_or(0);
        if difference != 0 {
            changes.push((key, difference, award.title.clone(), award.date));
        }
    }
    for (key, amount, title, date) in changes {
        sqlx::query(
            "INSERT INTO xp_transactions (user_id, source_key, amount, title, local_date)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(user_id)
        .bind(key)
        .bind(i32::try_from(amount).unwrap_or(0))
        .bind(title)
        .bind(date)
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

async fn total(db: &mut PgConnection, user_id: Uuid) -> Result<i64, ApiError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM xp_transactions WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?)
}

async fn balance(db: &mut PgConnection, user_id: Uuid) -> Result<i64, ApiError> {
    let spent: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(cost), 0)::bigint FROM purchases WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(&mut *db)
    .await?;
    Ok(total(db, user_id).await? - spent)
}

async fn facts(
    db: &mut PgConnection,
    user_id: Uuid,
    judgement: &Judgement,
    level: u32,
) -> Result<achievements::Facts, ApiError> {
    let overall = judgement.overall.clone();
    let (focus_seconds, journal_entries): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COALESCE(SUM(duration_s), 0) FROM focus_sessions
                  WHERE user_id = $1 AND deleted_at IS NULL)::bigint,
                (SELECT COUNT(*) FROM journal_entries
                  WHERE user_id = $1 AND deleted_at IS NULL)",
    )
    .bind(user_id)
    .fetch_one(&mut *db)
    .await?;
    let milestones = store::milestones(&mut *db, user_id, None)
        .await?
        .iter()
        .filter(|m| m.completed_at.is_some())
        .count();
    let mut worked: Vec<NaiveDate> = judgement
        .journeys
        .iter()
        .flat_map(|j| &j.days)
        .filter(|d| !d.credit.is_zero())
        .map(|d| d.date)
        .collect();
    worked.sort_unstable();
    worked.dedup();
    let longest_journey = judgement
        .journeys
        .iter()
        .filter_map(|j| j.streak)
        .filter(|s| s.unit == streaks::Unit::Days)
        .map(|s| s.streak.best)
        .max()
        .unwrap_or(0);
    let count = |n: usize| u64::try_from(n).unwrap_or(0);
    Ok(achievements::Facts {
        worked_days: count(worked.len()),
        best_streak: u64::from(overall.global.best.max(longest_journey)),
        best_perfect_streak: u64::from(overall.perfect.best),
        journeys_completed: count(
            judgement
                .journeys
                .iter()
                .filter(|j| j.row.completed_at.is_some())
                .count(),
        ),
        focus_seconds: u64::try_from(focus_seconds).unwrap_or(0),
        journal_entries: u64::try_from(journal_entries).unwrap_or(0),
        milestones_done: count(milestones),
        level: u64::from(level),
    })
}

/// Records new achievements and takes back ones that are no longer true.
async fn unlock(
    db: &mut PgConnection,
    user_id: Uuid,
    all: &[achievements::Achievement],
) -> Result<(), ApiError> {
    for achievement in all {
        let query = if achievement.earned() {
            "INSERT INTO user_achievements (user_id, code) VALUES ($1, $2)
             ON CONFLICT (user_id, code) DO UPDATE
                 SET revoked_at = NULL WHERE user_achievements.revoked_at IS NOT NULL"
        } else {
            "UPDATE user_achievements SET revoked_at = clock_timestamp()
             WHERE user_id = $1 AND code = $2 AND revoked_at IS NULL"
        };
        sqlx::query(query)
            .bind(user_id)
            .bind(achievement.code)
            .execute(&mut *db)
            .await?;
    }
    Ok(())
}

async fn records(
    db: &mut PgConnection,
    user_id: Uuid,
    judgement: &Judgement,
) -> Result<Vec<Record>, ApiError> {
    let mut records = Vec::new();
    let mut add = |label: &str, value: String, detail: Option<String>| {
        records.push(Record {
            label: label.into(),
            value,
            detail,
        });
    };
    let days = |n: u32| format!("{n} {}", if n == 1 { "day" } else { "days" });
    let overall = judgement.overall.clone();
    if overall.global.best > 0 {
        add("Longest day streak", days(overall.global.best), None);
    }
    if overall.perfect.best > 0 {
        add(
            "Longest run of perfect days",
            days(overall.perfect.best),
            None,
        );
    }
    let journey = judgement
        .journeys
        .iter()
        .filter_map(|j| Some((j.streak?, &j.row.name)))
        .filter(|(s, _)| s.unit == streaks::Unit::Days && s.streak.best > 0)
        .max_by_key(|(s, _)| s.streak.best);
    if let Some((streak, name)) = journey {
        add(
            "Longest journey streak",
            days(streak.streak.best),
            Some(name.clone()),
        );
    }
    let minutes = |seconds: i64| {
        let m = seconds / 60;
        if m < 60 {
            format!("{m} m")
        } else {
            format!("{} h {} m", m / 60, m % 60)
        }
    };
    let longest: Option<(i32, NaiveDate)> = sqlx::query_as(
        "SELECT duration_s, local_date FROM focus_sessions
         WHERE user_id = $1 AND deleted_at IS NULL AND duration_s > 0
         ORDER BY duration_s DESC, ended_at LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    if let Some((seconds, date)) = longest {
        add(
            "Longest focus session",
            minutes(seconds.into()),
            Some(date.to_string()),
        );
    }
    let best_focus: Option<(i64, NaiveDate)> = sqlx::query_as(
        "SELECT SUM(duration_s)::bigint, local_date FROM focus_sessions
         WHERE user_id = $1 AND deleted_at IS NULL AND duration_s > 0
         GROUP BY local_date ORDER BY 1 DESC, 2 LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    if let Some((seconds, date)) = best_focus {
        add(
            "Most focus in a day",
            minutes(seconds),
            Some(date.to_string()),
        );
    }
    let best_xp: Option<(i64, NaiveDate)> = sqlx::query_as(
        "SELECT SUM(amount)::bigint, local_date FROM xp_transactions
         WHERE user_id = $1 GROUP BY local_date HAVING SUM(amount) > 0
         ORDER BY 1 DESC, 2 LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *db)
    .await?;
    if let Some((points, date)) = best_xp {
        add(
            "Most points in a day",
            format!("{points} XP"),
            Some(date.to_string()),
        );
    }
    Ok(records)
}

/// What was earned since the last celebration.
async fn news(db: &mut PgConnection, user_id: Uuid, xp_total: i64) -> Result<Vec<News>, ApiError> {
    let since: DateTime<Utc> = sqlx::query_scalar(
        "SELECT CASE WHEN celebrated_at = '-infinity' THEN 'epoch' ELSE celebrated_at END
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(&mut *db)
    .await?;
    let before: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM xp_transactions
         WHERE user_id = $1 AND created_at <= $2",
    )
    .bind(user_id)
    .bind(since)
    .fetch_one(&mut *db)
    .await?;
    let mut news = Vec::new();
    let level = xp::level(xp_total).level;
    if level > xp::level(before).level {
        news.push(News {
            title: format!("Level {level}"),
            detail: "You reached a new level.".into(),
        });
    }
    let big: Vec<(String, i32)> = sqlx::query_as(
        "SELECT title, amount FROM xp_transactions
         WHERE user_id = $1 AND created_at > $2 AND amount > 0
           AND (source_key LIKE 'milestone:%' OR source_key LIKE 'completed:%'
                OR source_key LIKE 'streak:%')
         ORDER BY created_at",
    )
    .bind(user_id)
    .bind(since)
    .fetch_all(&mut *db)
    .await?;
    // What counts may be less than the award, because of the daily limit.
    news.extend(big.into_iter().map(|(title, _)| News {
        title,
        detail: format!("A day counts up to {} XP.", xp::DAILY_LIMIT),
    }));
    Ok(news)
}

/// Brings the ledger and achievements up to date. Call inside a transaction that
/// holds the user's row.
async fn refresh(
    db: &mut PgConnection,
    user_id: Uuid,
) -> Result<(Judgement, Vec<achievements::Achievement>), ApiError> {
    let judgement = judge(&mut *db, user_id, None).await?;
    let zone = timezone(&judgement.user.timezone)?;
    let should = should_have(db, user_id, &judgement, zone).await?;
    settle(db, user_id, &should).await?;
    let level = xp::level(total(db, user_id).await?).level;
    let all = achievements::all(&facts(db, user_id, &judgement, level).await?);
    unlock(db, user_id, &all).await?;
    Ok((judgement, all))
}

pub async fn show(pool: &PgPool, user_id: Uuid) -> Result<Progression, ApiError> {
    let mut tx = pool.begin().await?;
    // One at a time per person, and never alongside a write.
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let (judgement, all) = refresh(&mut tx, user_id).await?;

    let points = total(&mut tx, user_id).await?;
    let level = xp::level(points);
    let today_xp: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM xp_transactions
         WHERE user_id = $1 AND local_date = $2",
    )
    .bind(user_id)
    .bind(judgement.today)
    .fetch_one(&mut *tx)
    .await?;
    let unlocked: HashMap<String, DateTime<Utc>> = sqlx::query_as(
        "SELECT code, unlocked_at FROM user_achievements
         WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();
    let since: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT NULLIF(celebrated_at, '-infinity') FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
    let mut news = news(&mut tx, user_id, points).await?;
    news.extend(all.iter().filter_map(|a| {
        let at = unlocked.get(a.code)?;
        since.is_none_or(|since| *at > since).then(|| News {
            title: a.title.into(),
            detail: a.description.into(),
        })
    }));
    let history = sqlx::query_as(
        "SELECT id, title, amount, local_date FROM xp_transactions
         WHERE user_id = $1 ORDER BY local_date DESC, created_at DESC, id DESC LIMIT 60",
    )
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await?;
    let shop = shop(&mut tx, user_id, &judgement).await?;
    let freezes = freezes(&judgement);
    let records = records(&mut tx, user_id, &judgement).await?;
    let balance = balance(&mut tx, user_id).await?;
    tx.commit().await?;

    Ok(Progression {
        enabled: judgement.user.gamification,
        level: level.level,
        xp: points,
        xp_into_level: level.into,
        xp_for_level: level.span,
        today_xp,
        balance,
        daily_limit: xp::DAILY_LIMIT,
        shop,
        freezes,
        news,
        achievements: all
            .iter()
            .map(|a| AchievementView {
                code: a.code.into(),
                title: a.title.into(),
                description: a.description.into(),
                current: a.current,
                target: a.target,
                unlocked_at: unlocked.get(a.code).copied(),
            })
            .collect(),
        records,
        history,
    })
}

/// Marks everything earned so far as celebrated. Repeating it changes nothing
/// that matters.
pub async fn seen(pool: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    sqlx::query("UPDATE users SET celebrated_at = clock_timestamp() WHERE id = $1")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn shop(
    db: &mut PgConnection,
    user_id: Uuid,
    judgement: &Judgement,
) -> Result<Vec<ShopItem>, ApiError> {
    let breaks = days::held(&mut *db, user_id).await?;
    let overall = judgement.overall.clone();
    Ok(Item::ALL
        .into_iter()
        .map(|item| ShopItem {
            code: item.code().into(),
            title: item.title().into(),
            description: item.description().into(),
            price: item.price(),
            held: match item {
                Item::StreakFreeze => overall.bought_streak_freezes,
                Item::DayFreeze => overall.day_freezes,
                Item::LongerBreak => breaks.longer,
                Item::ExtraBreak => breaks.extra,
            },
        })
        .collect())
}

fn freezes(judgement: &Judgement) -> Freezes {
    let overall = judgement.overall.clone();
    Freezes {
        day: overall.day_freezes,
        toward_day: overall.toward_day_freeze,
        day_every: streaks::DAY_FREEZE_AFTER,
        streak_every: streaks::STREAK_FREEZE_AFTER,
        journeys: judgement
            .journeys
            .iter()
            .filter(|j| j.row.status == "active")
            .filter_map(|j| {
                let streak = j.streak.filter(|s| s.unit == streaks::Unit::Days)?;
                Some(JourneyFreezes {
                    journey_id: j.row.id,
                    name: j.row.name.clone(),
                    held: streak.freezes,
                    toward: streak.toward_freeze,
                })
            })
            .collect(),
    }
}

/// Buys one item. The balance is worked out afresh first.
pub async fn buy(
    pool: &PgPool,
    user_id: Uuid,
    op: &Operation,
    item: Item,
) -> Result<Saved, ApiError> {
    let mut write = match Write::begin(pool, user_id, op).await? {
        Begin::Repeat(saved) => return Ok(saved),
        Begin::New(write) => write,
    };
    refresh(&mut write.tx, user_id).await?;
    if balance(&mut write.tx, user_id).await? < item.price() {
        return Err(ApiError::NotEnoughXp);
    }
    let today = crate::services::journeys::today(&mut write.tx, user_id).await?;
    sqlx::query(
        "INSERT INTO purchases (user_id, item, cost, local_date, change_seq)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(item.code())
    .bind(i32::try_from(item.price()).unwrap_or(i32::MAX))
    .bind(today)
    .bind(write.seq)
    .execute(&mut *write.tx)
    .await?;
    write.finish(StatusCode::NO_CONTENT, &json!(null)).await
}
