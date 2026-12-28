//! What the tray shows while a timer runs, and the notification when its time is
//! up. The server holds the real session; this only counts on from what the
//! screen last heard, so it keeps going while the window is minimised.

use std::{sync::Mutex, time::SystemTime};

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timer {
    /// Tells one session from the next.
    pub id: String,
    pub label: String,
    /// Seconds already run.
    pub elapsed_s: u64,
    /// Absent for a stopwatch.
    pub planned_s: Option<u64>,
    pub paused: bool,
    /// A break rather than focus.
    pub rest: bool,
}

struct Running {
    timer: Timer,
    // The wall clock, not a monotonic one: a sleeping laptop must still count.
    set_at: SystemTime,
    announced: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Announcement {
    pub title: &'static str,
    pub body: String,
}

#[derive(Default)]
pub struct TimerState(Mutex<Option<Running>>);

impl Running {
    fn elapsed(&self, now: SystemTime) -> u64 {
        let since = if self.timer.paused {
            0
        } else {
            now.duration_since(self.set_at)
                .map_or(0, |passed| passed.as_secs())
        };
        self.timer.elapsed_s.saturating_add(since)
    }

    /// Says once that the time is up.
    fn due(&mut self, now: SystemTime) -> Option<Announcement> {
        let planned = self.timer.planned_s?;
        if self.announced || self.elapsed(now) < planned {
            return None;
        }
        self.announced = true;
        Some(Announcement {
            title: if self.timer.rest {
                "Break over"
            } else {
                "Focus finished"
            },
            body: self.timer.label.clone(),
        })
    }
}

fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

impl TimerState {
    /// Shows a new timer, or none. A countdown that ran out just before being
    /// replaced is still announced.
    pub fn set(&self, timer: Option<Timer>, now: SystemTime) -> Option<Announcement> {
        let Ok(mut current) = self.0.lock() else {
            return None;
        };
        let announcement = current.as_mut().and_then(|running| running.due(now));
        let announced = current.as_ref().is_some_and(|running| {
            running.announced && timer.as_ref().is_some_and(|t| t.id == running.timer.id)
        });
        *current = timer.map(|timer| Running {
            timer,
            set_at: now,
            announced,
        });
        announcement
    }

    /// The text for the tray, and a notification if one is due.
    pub fn tick(&self, now: SystemTime) -> (String, Option<Announcement>) {
        let Ok(mut current) = self.0.lock() else {
            return (String::new(), None);
        };
        let Some(running) = current.as_mut() else {
            return (String::new(), None);
        };
        let elapsed = running.elapsed(now);
        let shown = match running.timer.planned_s {
            Some(planned) => planned.saturating_sub(elapsed),
            None => elapsed,
        };
        let text = if running.timer.paused {
            format!("Paused {}", clock(shown))
        } else {
            clock(shown)
        };
        (text, running.due(now))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds)
    }

    fn countdown(elapsed_s: u64, paused: bool) -> Timer {
        Timer {
            id: "one".into(),
            label: "Read".into(),
            elapsed_s,
            planned_s: Some(60),
            paused,
            rest: false,
        }
    }

    #[test]
    fn counts_down_and_announces_once() {
        let state = TimerState::default();
        assert_eq!(state.set(Some(countdown(0, false)), at(0)), None);
        assert_eq!(state.tick(at(15)), ("00:45".into(), None));
        let (text, announcement) = state.tick(at(61));
        assert_eq!(text, "00:00");
        assert_eq!(announcement.map(|a| a.title), Some("Focus finished"));
        assert_eq!(state.tick(at(62)).1, None);
        // The screen sending the same session again does not repeat it.
        assert_eq!(state.set(Some(countdown(60, false)), at(63)), None);
        assert_eq!(state.tick(at(64)).1, None);
    }

    #[test]
    fn a_timer_cleared_as_it_ends_is_still_announced() {
        let state = TimerState::default();
        state.set(Some(countdown(0, false)), at(0));
        assert!(state.set(None, at(60)).is_some());
        assert_eq!(state.tick(at(61)), (String::new(), None));
    }

    #[test]
    fn a_paused_timer_stands_still() {
        let state = TimerState::default();
        state.set(Some(countdown(10, true)), at(0));
        assert_eq!(state.tick(at(500)), ("Paused 00:50".into(), None));
        assert_eq!(clock(3723), "1:02:03");
    }
}
