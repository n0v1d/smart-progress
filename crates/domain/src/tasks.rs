//! Tasks, subtasks and what each one waits for (CALCULATIONS.md section 3).
//!
//! Tasks refer to each other by their index in one journey's list, which is in
//! the order the user sees.

use chrono::NaiveDate;

#[derive(Debug, Clone, Default)]
pub struct Task {
    /// The task this is a subtask of. One level only.
    pub parent: Option<usize>,
    /// Tasks to finish before this one.
    pub needs: Vec<usize>,
    pub weight: u32,
    /// Ticked. Only meaningful on a task without subtasks.
    pub ticked: bool,
    /// 0 is the highest.
    pub priority_rank: u8,
    pub due: Option<NaiveDate>,
}

fn subtasks(tasks: &[Task], of: usize) -> impl Iterator<Item = usize> + '_ {
    (0..tasks.len()).filter(move |&i| tasks[i].parent == Some(of))
}

pub fn is_leaf(tasks: &[Task], index: usize) -> bool {
    subtasks(tasks, index).next().is_none()
}

/// A task with subtasks is done when all of them are.
pub fn is_done(tasks: &[Task], index: usize) -> bool {
    if is_leaf(tasks, index) {
        tasks[index].ticked
    } else {
        subtasks(tasks, index).all(|i| tasks[i].ticked)
    }
}

/// Weight done and weight in all, counting only tasks without subtasks.
pub fn progress(tasks: &[Task]) -> (u32, u32) {
    (0..tasks.len())
        .filter(|&i| is_leaf(tasks, i))
        .fold((0, 0), |(done, total), i| {
            let weight = tasks[i].weight;
            (
                done + if tasks[i].ticked { weight } else { 0 },
                total + weight,
            )
        })
}

/// What a task waits for itself, and what its parent waits for.
fn needed(tasks: &[Task], index: usize) -> impl Iterator<Item = usize> + '_ {
    let inherited = tasks[index]
        .parent
        .into_iter()
        .flat_map(|parent| tasks[parent].needs.iter().copied());
    tasks[index].needs.iter().copied().chain(inherited)
}

/// The unfinished tasks standing in the way of this one.
pub fn blocked_by(tasks: &[Task], index: usize) -> Vec<usize> {
    let mut open: Vec<usize> = needed(tasks, index)
        .filter(|&i| !is_done(tasks, i))
        .collect();
    open.sort_unstable();
    open.dedup();
    open
}

/// Whether some task could never be finished, because it waits for itself. A
/// parent waits for its subtasks as much as for anything it needs.
pub fn deadlocked(tasks: &[Task]) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        New,
        Open,
        Clear,
    }
    fn visit(tasks: &[Task], index: usize, marks: &mut [Mark]) -> bool {
        match marks[index] {
            Mark::Open => return true,
            Mark::Clear => return false,
            Mark::New => marks[index] = Mark::Open,
        }
        let looped = needed(tasks, index)
            .chain(subtasks(tasks, index))
            .any(|next| visit(tasks, next, marks));
        marks[index] = Mark::Clear;
        looped
    }
    let mut marks = vec![Mark::New; tasks.len()];
    (0..tasks.len()).any(|i| visit(tasks, i, &mut marks))
}

/// The task to do next.
pub fn next(tasks: &[Task]) -> Option<usize> {
    (0..tasks.len())
        .filter(|&i| is_leaf(tasks, i) && !tasks[i].ticked && blocked_by(tasks, i).is_empty())
        .min_by_key(|&i| {
            let task = &tasks[i];
            (task.priority_rank, task.due.is_none(), task.due, i)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(ticked: bool) -> Task {
        Task {
            weight: 1,
            ticked,
            priority_rank: 1,
            ..Task::default()
        }
    }

    fn under(parent: usize, ticked: bool) -> Task {
        Task {
            parent: Some(parent),
            ..task(ticked)
        }
    }

    #[test]
    fn a_parent_is_made_of_its_subtasks() {
        let mut tasks = vec![task(false), under(0, true), under(0, false), task(false)];
        tasks[0].weight = 50;
        tasks[3].weight = 2;
        assert!(!is_done(&tasks, 0));
        // The parent's own weight is ignored.
        assert_eq!(progress(&tasks), (1, 4));
        tasks[2].ticked = true;
        assert!(is_done(&tasks, 0));
    }

    #[test]
    fn a_subtask_waits_for_what_its_parent_needs() {
        let mut tasks = vec![task(false), task(false), under(1, false)];
        tasks[1].needs = vec![0];
        assert_eq!(blocked_by(&tasks, 2), vec![0]);
        tasks[0].ticked = true;
        assert!(blocked_by(&tasks, 2).is_empty());
    }

    #[test]
    fn needs_that_go_round_are_a_deadlock() {
        let mut tasks = vec![task(false), task(false), task(false)];
        tasks[0].needs = vec![1];
        tasks[1].needs = vec![2];
        assert!(!deadlocked(&tasks));
        tasks[2].needs = vec![0];
        assert!(deadlocked(&tasks));
    }

    #[test]
    fn a_subtask_cannot_wait_for_its_parent() {
        let mut tasks = vec![task(false), under(0, false)];
        tasks[1].needs = vec![0];
        assert!(deadlocked(&tasks));
        // Nor through something that needs the parent.
        let mut tasks = vec![task(false), under(0, false), task(false)];
        tasks[1].needs = vec![2];
        tasks[2].needs = vec![0];
        assert!(deadlocked(&tasks));
    }

    #[test]
    fn next_skips_what_is_done_or_blocked() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 3, d);
        let mut tasks = vec![task(true), task(false), task(false), task(false)];
        tasks[1].priority_rank = 0;
        tasks[1].needs = vec![3];
        tasks[3].due = day(9);
        assert_eq!(next(&tasks), Some(3), "a due date comes before none");
        tasks[3].ticked = true;
        assert_eq!(next(&tasks), Some(1), "now free, and most urgent");
    }

    #[test]
    fn nothing_to_suggest_when_all_is_done() {
        assert_eq!(next(&[]), None);
        assert_eq!(next(&[task(true)]), None);
    }
}
