//! The plan a model keeps while it works.

/// How far one step of the plan is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    Todo,
    Now,
    Done,
}

/// One line of the model's plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub state: StepState,
    pub text: String,
}

/// The steps of a plan block: `- [x] done`, `- [~] doing`, `- [ ] to do`.
pub fn steps(body: &str) -> Vec<Step> {
    body.lines()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches(['-', '*']).trim_start();
            let mark = l.strip_prefix('[')?;
            let (mark, text) = mark.split_once(']')?;
            let state = match mark.trim() {
                "" => StepState::Todo,
                "x" | "X" => StepState::Done,
                _ => StepState::Now,
            };
            let text = text.trim();
            (!text.is_empty()).then(|| Step {
                state,
                text: text.to_string(),
            })
        })
        .collect()
}

/// Told with every result while steps are open, because small models forget to mark them.
pub fn reminder(steps: &[Step]) -> Option<String> {
    let done = steps.iter().filter(|s| s.state == StepState::Done).count();
    (done < steps.len()).then(|| {
        format!(
            "Your plan: {done} of {} steps are marked as done. Send the whole plan again with every \
finished step as [x], also together with your last words when the work is finished.",
            steps.len()
        )
    })
}

/// A request that came to its end also finished the step it was on.
pub fn settle(steps: &mut [Step]) {
    for s in steps.iter_mut().filter(|s| s.state == StepState::Now) {
        s.state = StepState::Done;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_steps_are_recalled_and_the_current_one_is_settled() {
        let mut list = steps("- [x] a\n- [~] b\n- [ ] c");
        assert!(reminder(&list).unwrap().contains("1 of 3"));
        settle(&mut list);
        assert_eq!(list[1].state, StepState::Done);
        assert_eq!(list[2].state, StepState::Todo);
        assert_eq!(reminder(&list[..2]), None);
        assert_eq!(reminder(&[]), None);
    }
}
