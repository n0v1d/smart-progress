//! Badges. Each is a count that has to reach a number, so a locked one can show
//! how far along it is.

/// What has happened so far.
#[derive(Debug, Clone, Copy, Default)]
pub struct Facts {
    /// Days with any work at all.
    pub worked_days: u64,
    pub best_streak: u64,
    pub best_perfect_streak: u64,
    pub journeys_completed: u64,
    pub focus_seconds: u64,
    pub journal_entries: u64,
    pub milestones_done: u64,
    pub level: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Achievement {
    pub code: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub target: u64,
    pub current: u64,
}

impl Achievement {
    pub fn earned(&self) -> bool {
        self.current >= self.target
    }
}

pub fn all(facts: &Facts) -> Vec<Achievement> {
    let hours = facts.focus_seconds / 3600;
    [
        (
            "first_day",
            "First step",
            "Record a day of work.",
            1,
            facts.worked_days,
        ),
        (
            "streak_7",
            "One week",
            "Keep a 7-day streak.",
            7,
            facts.best_streak,
        ),
        (
            "streak_30",
            "One month",
            "Keep a 30-day streak.",
            30,
            facts.best_streak,
        ),
        (
            "streak_100",
            "Hundred days",
            "Keep a 100-day streak.",
            100,
            facts.best_streak,
        ),
        (
            "perfect_7",
            "Perfect week",
            "Meet every target 7 planned days running.",
            7,
            facts.best_perfect_streak,
        ),
        (
            "finisher",
            "Finisher",
            "Complete a journey.",
            1,
            facts.journeys_completed,
        ),
        (
            "finisher_5",
            "Follow-through",
            "Complete five journeys.",
            5,
            facts.journeys_completed,
        ),
        (
            "milestone",
            "Checkpoint",
            "Reach a milestone.",
            1,
            facts.milestones_done,
        ),
        (
            "focus_10",
            "Deep work",
            "Focus for 10 hours in all.",
            10,
            hours,
        ),
        (
            "focus_100",
            "Deeper work",
            "Focus for 100 hours in all.",
            100,
            hours,
        ),
        (
            "journal_10",
            "Note taker",
            "Write 10 journal entries.",
            10,
            facts.journal_entries,
        ),
        (
            "journal_50",
            "Chronicler",
            "Write 50 journal entries.",
            50,
            facts.journal_entries,
        ),
        ("level_5", "Level 5", "Reach level 5.", 5, facts.level),
        ("level_10", "Level 10", "Reach level 10.", 10, facts.level),
    ]
    .into_iter()
    .map(|(code, title, description, target, current)| Achievement {
        code,
        title,
        description,
        target,
        current: current.min(target),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_stops_at_the_target() {
        let facts = Facts {
            best_streak: 12,
            focus_seconds: 11 * 3600,
            ..Facts::default()
        };
        let all = all(&facts);
        let find = |code| *all.iter().find(|a| a.code == code).unwrap();
        assert!(find("streak_7").earned());
        assert_eq!(find("streak_7").current, 7);
        assert!(!find("streak_30").earned());
        assert_eq!(find("streak_30").current, 12);
        assert!(find("focus_10").earned());
    }
}
