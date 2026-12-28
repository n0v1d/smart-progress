//! Where a journey is in its life, and which moves make sense.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idea,
    Planned,
    Active,
    Paused,
    Completed,
    Archived,
    Discontinued,
}

impl Status {
    pub const ALL: [Self; 7] = [
        Self::Idea,
        Self::Planned,
        Self::Active,
        Self::Paused,
        Self::Completed,
        Self::Archived,
        Self::Discontinued,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "idea" => Some(Self::Idea),
            "planned" => Some(Self::Planned),
            "active" => Some(Self::Active),
            "paused" => Some(Self::Paused),
            "completed" => Some(Self::Completed),
            "archived" => Some(Self::Archived),
            "discontinued" => Some(Self::Discontinued),
            _ => None,
        }
    }

    /// A new journey is something you are starting, plan to start, or might.
    pub fn can_start_as(self) -> bool {
        matches!(self, Self::Idea | Self::Planned | Self::Active)
    }

    pub fn can_become(self, next: Self) -> bool {
        use Status::{Active, Archived, Completed, Discontinued, Idea, Paused, Planned};
        matches!(
            (self, next),
            (Idea, Planned | Active | Archived | Discontinued)
                | (Planned, Idea | Active | Archived | Discontinued)
                | (Active, Paused | Completed | Archived | Discontinued)
                | (Paused, Active | Completed | Archived | Discontinued)
                | (Completed, Active | Archived)
                | (Archived, Planned | Active)
                | (Discontinued, Planned | Active | Archived)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_journey_moves_in_sensible_steps() {
        assert!(Status::Active.can_become(Status::Paused));
        assert!(Status::Paused.can_become(Status::Active));
        assert!(Status::Completed.can_become(Status::Active), "reopening");
        assert!(!Status::Idea.can_become(Status::Completed));
        assert!(!Status::Planned.can_become(Status::Paused));
        assert!(!Status::Active.can_become(Status::Active));
        assert!(!Status::Completed.can_start_as());
    }
}
