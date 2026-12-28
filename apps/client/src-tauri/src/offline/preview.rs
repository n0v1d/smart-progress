//! What a screen should show for a change the server has not seen yet. Only the
//! figures the change touches are worked out, with the same rules the server
//! uses. Streaks and groupings wait for the server.

use momentum_domain::progress;
use rust_decimal::{Decimal, prelude::ToPrimitive};
use serde_json::{Value, json};

fn number(value: &Value) -> Option<Decimal> {
    value.as_str()?.parse().ok()
}

fn text(value: Decimal) -> Value {
    Value::String(value.normalize().to_string())
}

/// A journey is recognised by what only it has.
fn is_journey(value: &Value) -> bool {
    value["metric"]["id"].is_string() && value["today"].is_object()
}

/// Calls `change` on every journey found anywhere in an answer.
pub fn each_journey(value: &mut Value, change: &mut dyn FnMut(&mut Value)) {
    if is_journey(value) {
        change(value);
        return;
    }
    match value {
        Value::Array(items) => items.iter_mut().for_each(|v| each_journey(v, change)),
        Value::Object(map) => map.values_mut().for_each(|v| each_journey(v, change)),
        _ => {}
    }
}

/// Updates one measure. Returns how much its total moved.
fn apply_to_metric(metric: &mut Value, kind: &str, amount: Decimal) -> Option<Decimal> {
    let before = number(&metric["current"])?;
    let after = if kind == "add" {
        before.checked_add(amount)?
    } else {
        amount
    };
    metric["current"] = text(after);
    if let Some(target) = number(&metric["target_value"]) {
        metric["percent"] = progress::percent(after, target)
            .and_then(|p| progress::display_percent(p).to_i32())
            .map_or(Value::Null, Value::from);
        metric["remaining"] = text(progress::remaining(after, target));
    }
    if let Some(revision) = metric["revision"].as_i64() {
        metric["revision"] = json!(revision + 1);
    }
    Some(after - before)
}

/// Counts work towards today.
fn apply_to_today(today: &mut Value, moved: Decimal) {
    let Some(credit) = number(&today["credit"]).and_then(|c| c.checked_add(moved)) else {
        return;
    };
    today["credit"] = text(credit);
    let reached = |key: &str| number(&today[key]).is_some_and(|goal| credit >= goal);
    let (min, full) = (reached("min_target"), reached("full_target"));
    for (left, goal) in [("left_min", "min_target"), ("left_full", "full_target")] {
        if let Some(goal) = number(&today[goal]) {
            today[left] = text((goal - credit).max(Decimal::ZERO));
        }
    }
    if matches!(today["status"].as_str(), Some("pending" | "met_min")) {
        if full {
            today["status"] = "met_full".into();
        } else if min {
            today["status"] = "met_min".into();
        }
    }
}

/// Applies a progress entry to a journey, if the measure is one of its own.
/// Returns the measure's new total.
pub fn apply_entry(
    journey: &mut Value,
    metric_id: &str,
    kind: &str,
    amount: Decimal,
    today: bool,
) -> Option<String> {
    if journey["metric"]["id"] == metric_id {
        let moved = apply_to_metric(&mut journey["metric"], kind, amount)?;
        if today {
            apply_to_today(&mut journey["today"], moved);
        }
        return journey["metric"]["current"].as_str().map(Into::into);
    }
    let other = journey["other_metrics"]
        .as_array_mut()?
        .iter_mut()
        .find(|m| m["id"] == metric_id)?;
    apply_to_metric(other, kind, amount)?;
    other["current"].as_str().map(Into::into)
}

/// Ticks a task in a list answer. Returns its title.
pub fn apply_task(list: &mut Value, task_id: &str, done: bool, on: &str) -> Option<String> {
    let task = list["items"]
        .as_array_mut()?
        .iter_mut()
        .find(|t| t["id"] == task_id)?;
    task["done"] = done.into();
    task["done_on"] = if done { on.into() } else { Value::Null };
    task["title"].as_str().map(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journey() -> Value {
        json!({
            "metric": { "id": "m", "current": "26", "target_value": "100", "percent": 26,
                        "remaining": "74", "revision": 3 },
            "other_metrics": [{ "id": "o", "current": "5", "target_value": null,
                                "percent": null, "remaining": null, "revision": 1 }],
            "today": { "credit": "0", "status": "pending", "min_target": "1",
                       "full_target": "2", "left_min": "1", "left_full": "2" }
        })
    }

    #[test]
    fn an_entry_moves_the_total_and_the_day() {
        let mut view = json!({ "items": [{ "journey": journey() }] });
        let mut seen = 0;
        each_journey(&mut view, &mut |j| {
            seen += 1;
            apply_entry(j, "m", "add", Decimal::ONE, true);
        });
        assert_eq!(seen, 1);
        let j = &view["items"][0]["journey"];
        assert_eq!(j["metric"]["current"], "27");
        assert_eq!(j["metric"]["percent"], 27);
        assert_eq!(j["metric"]["remaining"], "73");
        assert_eq!(j["metric"]["revision"], 4);
        assert_eq!(j["today"]["status"], "met_min");
        assert_eq!(j["today"]["left_full"], "1");
    }

    #[test]
    fn a_new_total_replaces_and_a_late_entry_leaves_today_alone() {
        let mut j = journey();
        apply_entry(&mut j, "m", "set", Decimal::from(40), false);
        assert_eq!(j["metric"]["current"], "40");
        assert_eq!(j["today"]["credit"], "0");
        assert_eq!(
            apply_entry(&mut j, "o", "add", Decimal::ONE, true).as_deref(),
            Some("6")
        );
        assert_eq!(j["metric"]["current"], "40");
    }

    #[test]
    fn ticks_a_task() {
        let mut list = json!({ "items": [{ "id": "t", "title": "Read", "done": false }] });
        assert_eq!(
            apply_task(&mut list, "t", true, "2026-12-28").as_deref(),
            Some("Read")
        );
        assert_eq!(list["items"][0]["done_on"], "2026-12-28");
        assert_eq!(apply_task(&mut list, "x", true, "2026-12-28"), None);
    }
}
