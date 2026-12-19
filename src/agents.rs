use crate::payload::{AgentEvent, Signal, project_name};
use std::collections::BTreeMap;

const STALE_SECONDS: f64 = 3600.0;

#[derive(Clone, Debug)]
pub struct Job {
    pub key: String,
    pub session_key: String,
    pub source: String,
    pub cwd: String,
    pub helper_type: String,
    pub actor: Option<usize>,
    pub working: bool,
    pub detail: String,
    pub last_seen: f64,
}

impl Job {
    pub fn is_helper(&self) -> bool {
        self.key != self.session_key
    }

    pub fn project(&self) -> String {
        project_name(&self.cwd)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Started(usize),
    Finished(usize),
    Failed(usize),
    Stopped(usize),
    Released(usize),
}

#[derive(Default)]
pub struct Agents {
    pub jobs: Vec<Job>,
}

impl Agents {
    pub fn job_of(&self, actor: usize) -> Option<&Job> {
        self.jobs.iter().find(|job| job.actor == Some(actor))
    }

    pub fn is_working(&self, actor: usize) -> bool {
        self.job_of(actor).is_some_and(|job| job.working)
    }

    pub fn waiting(&self) -> usize {
        self.jobs.iter().filter(|job| job.working && job.actor.is_none()).count()
    }

    pub fn apply(&mut self, event: &AgentEvent, now: f64, reserved: &[Option<String>], offset: usize) -> Vec<Reaction> {
        let mut reactions = Vec::new();
        let key = event.key();
        match event.signal {
            Signal::Connected => {
                self.ensure(event, now);
            }
            Signal::Prompt | Signal::Tool | Signal::HelperStarted | Signal::Permission => {
                let index = self.ensure(event, now);
                let job = &mut self.jobs[index];
                let was_working = std::mem::replace(&mut job.working, true);
                if !event.tool.is_empty() {
                    job.detail = format!("{} {}", event.tool, event.detail.lines().next().unwrap_or_default()).trim().to_owned();
                }
                self.place_waiting(reserved, offset, &mut reactions);
                if !was_working
                    && let Some(actor) = self.jobs.iter().find(|job| job.key == key).and_then(|job| job.actor)
                    && !reactions.contains(&Reaction::Started(actor))
                {
                    reactions.push(Reaction::Started(actor));
                }
            }
            Signal::ToolDone | Signal::ToolFailed => {
                if let Some(job) = self.find(&key) {
                    job.last_seen = now;
                    if event.signal == Signal::ToolFailed && let Some(actor) = job.actor {
                        reactions.push(Reaction::Failed(actor));
                    }
                }
            }
            Signal::TurnDone | Signal::TurnFailed | Signal::Interrupted => {
                if let Some(job) = self.find(&key) {
                    job.last_seen = now;
                    let was_working = std::mem::replace(&mut job.working, false);
                    job.detail.clear();
                    if let (true, Some(actor)) = (was_working, job.actor) {
                        reactions.push(match event.signal {
                            Signal::TurnDone => Reaction::Finished(actor),
                            Signal::TurnFailed => Reaction::Failed(actor),
                            _ => Reaction::Stopped(actor),
                        });
                    }
                }
                self.place_waiting(reserved, offset, &mut reactions);
            }
            Signal::HelperDone => {
                if let Some(index) = self.jobs.iter().position(|job| job.key == key)
                    && let Some(actor) = self.jobs.remove(index).actor
                {
                    reactions.push(Reaction::Finished(actor));
                }
                self.place_waiting(reserved, offset, &mut reactions);
            }
            Signal::Ended => {
                let session = event.session_key();
                self.drop_jobs(|job| job.session_key == session, &mut reactions);
                self.place_waiting(reserved, offset, &mut reactions);
            }
        }
        reactions
    }

    pub fn expire(&mut self, now: f64) -> Vec<Reaction> {
        let mut reactions = Vec::new();
        self.drop_jobs(|job| now - job.last_seen > STALE_SECONDS, &mut reactions);
        reactions
    }

    fn drop_jobs(&mut self, matches: impl Fn(&Job) -> bool, reactions: &mut Vec<Reaction>) {
        self.jobs.retain(|job| {
            let drop = matches(job);
            if let (true, Some(actor)) = (drop, job.actor) {
                reactions.push(Reaction::Released(actor));
            }
            !drop
        });
    }

    fn find(&mut self, key: &str) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.key == key)
    }

    fn ensure(&mut self, event: &AgentEvent, now: f64) -> usize {
        let key = event.key();
        let index = self.jobs.iter().position(|job| job.key == key).unwrap_or_else(|| {
            self.jobs.push(Job {
                key,
                session_key: event.session_key(),
                source: event.source.clone(),
                cwd: String::new(),
                helper_type: event.helper_type.clone(),
                actor: None,
                working: false,
                detail: String::new(),
                last_seen: now,
            });
            self.jobs.len() - 1
        });
        let job = &mut self.jobs[index];
        job.last_seen = now;
        if !event.cwd.is_empty() && job.cwd.is_empty() {
            job.cwd = event.cwd.clone();
        }
        index
    }

    fn place_waiting(&mut self, reserved: &[Option<String>], offset: usize, reactions: &mut Vec<Reaction>) {
        for index in 0..self.jobs.len() {
            if !self.jobs[index].working || self.jobs[index].actor.is_some() {
                continue;
            }
            let Some(actor) = self.choose(index, reserved, offset) else {
                continue;
            };
            for job in &mut self.jobs {
                if job.actor == Some(actor) {
                    job.actor = None;
                }
            }
            self.jobs[index].actor = Some(actor);
            reactions.push(Reaction::Started(actor));
        }
    }

    fn choose(&self, index: usize, reserved: &[Option<String>], offset: usize) -> Option<usize> {
        let job = &self.jobs[index];
        let count = reserved.len();
        let order: Vec<usize> = (0..count).map(|step| (step + offset) % count.max(1)).collect();
        let idle = |actor: &usize| !self.is_working(*actor);
        let free = |actor: &usize| self.job_of(*actor).is_none();
        let pinned_here = |actor: &usize| !job.is_helper() && reserved[*actor].as_deref() == Some(job.cwd.as_str());
        let unpinned = |actor: &usize| reserved[*actor].is_none();
        let first = |test: &dyn Fn(&usize) -> bool| order.iter().copied().find(|actor| test(actor));
        first(&|a| pinned_here(a) && idle(a))
            .or_else(|| first(&|a| unpinned(a) && free(a)))
            .or_else(|| first(&|a| free(a)))
            .or_else(|| first(&idle))
    }
}

pub fn reservations(ids: &[&str], pins: &BTreeMap<String, String>) -> Vec<Option<String>> {
    ids.iter().map(|id| pins.iter().find(|(_, actor)| actor == id).map(|(cwd, _)| cwd.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payload::parse;
    use serde_json::json;

    fn event(name: &str, session: &str, helper: &str) -> AgentEvent {
        parse("claude", &json!({"hook_event_name": name, "session_id": session, "agent_id": helper, "agent_type": "Explore", "cwd": format!("/work/{session}")})).unwrap()
    }

    #[test]
    fn sessions_and_helpers_take_different_characters() {
        let mut agents = Agents::default();
        let free = vec![None; 3];
        assert_eq!(agents.apply(&event("UserPromptSubmit", "a", ""), 0.0, &free, 0), [Reaction::Started(0)]);
        assert_eq!(agents.apply(&event("SubagentStart", "a", "h"), 0.0, &free, 0), [Reaction::Started(1)]);
        assert_eq!(agents.apply(&event("SubagentStop", "a", "h"), 0.0, &free, 0), [Reaction::Finished(1)]);
        assert_eq!(agents.apply(&event("Stop", "a", ""), 0.0, &free, 0), [Reaction::Finished(0)]);
        assert!(!agents.is_working(0));
        assert_eq!(agents.apply(&event("UserPromptSubmit", "a", ""), 0.0, &free, 2), [Reaction::Started(0)]);
    }

    #[test]
    fn pinned_character_takes_its_project() {
        let mut agents = Agents::default();
        let reserved = vec![None, None, Some("/work/a".to_owned())];
        assert_eq!(agents.apply(&event("UserPromptSubmit", "a", ""), 0.0, &reserved, 0), [Reaction::Started(2)]);
        assert_eq!(agents.apply(&event("UserPromptSubmit", "b", ""), 0.0, &reserved, 0), [Reaction::Started(0)]);
    }

    #[test]
    fn overflow_waits_until_someone_is_free() {
        let mut agents = Agents::default();
        let free = vec![None; 1];
        agents.apply(&event("UserPromptSubmit", "a", ""), 0.0, &free, 0);
        agents.apply(&event("UserPromptSubmit", "b", ""), 0.0, &free, 0);
        assert_eq!(agents.waiting(), 1);
        let reactions = agents.apply(&event("SessionEnd", "a", ""), 0.0, &free, 0);
        assert_eq!(reactions, [Reaction::Released(0), Reaction::Started(0)]);
        assert_eq!(agents.waiting(), 0);
    }

    #[test]
    fn silent_jobs_expire() {
        let mut agents = Agents::default();
        agents.apply(&event("UserPromptSubmit", "a", ""), 0.0, &[None], 0);
        assert!(agents.expire(10.0).is_empty());
        assert_eq!(agents.expire(STALE_SECONDS + 1.0), [Reaction::Released(0)]);
    }
}
