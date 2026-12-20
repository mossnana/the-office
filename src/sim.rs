use crate::agents::{Agents, Reaction};
use crate::cast::Cast;
use crate::layout::{Layout, Place, site_of, yaw_towards};
use crate::pose::{Anim, Pose, Prop};
use crate::rng::Rng;
use glam::Vec2;
use std::f32::consts::{PI, TAU};

const WALK_SPEED: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Available,
    Playing,
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pace {
    Still,
    Gentle,
    Lively,
}

pub struct Bubble {
    pub text: String,
    pub until: f64,
}

struct Task {
    id: u64,
    target: Vec2,
    yaw: f32,
    seated: bool,
    anim: Anim,
    prop: Prop,
    line: Option<String>,
    duration: f64,
    ends: Option<f64>,
    homeward: bool,
}

pub struct Actor {
    pub pos: Vec2,
    pub yaw: f32,
    pub pose: Pose,
    pub prop: Prop,
    pub bubble: Option<Bubble>,
    pub head: Vec2,
    pub asking: bool,
    path: Vec<Vec2>,
    task: Option<Task>,
    seated: bool,
    anim: Anim,
    anim_since: f64,
    settling: bool,
    wander_until: f64,
}

impl Actor {
    pub fn is_seated(&self) -> bool {
        self.seated
    }

    pub fn is_walking(&self) -> bool {
        !self.path.is_empty()
    }
}

struct Chat {
    speakers: [usize; 2],
    task: u64,
    lines: Vec<String>,
    spoken: usize,
    next: f64,
}

pub struct World {
    pub cast: Cast,
    pub layout: Layout,
    pub actors: Vec<Actor>,
    pub agents: Agents,
    pub now: f64,
    pub lively: bool,
    rng: Rng,
    chats: Vec<Chat>,
    next_moment: f64,
    next_task: u64,
}

fn reading_time(text: &str) -> f64 {
    2.2 + text.chars().count() as f64 * 0.05
}

impl World {
    pub fn new(cast: Cast, layout: Layout, rng: Rng) -> Self {
        let actors = cast
            .characters
            .iter()
            .map(|character| {
                let desk = layout.desks[character.desk];
                let seated = !desk.standing;
                Actor {
                    pos: desk.seat(),
                    yaw: desk.yaw,
                    pose: Pose::of(Anim::Stand, 0.0, seated),
                    prop: Prop::None,
                    bubble: None,
                    head: Vec2::ZERO,
                    asking: false,
                    path: Vec::new(),
                    task: None,
                    seated,
                    anim: Anim::Stand,
                    anim_since: 0.0,
                    settling: false,
                    wander_until: 0.0,
                }
            })
            .collect();
        Self { cast, layout, actors, agents: Agents::default(), now: 0.0, lively: true, rng, chats: Vec::new(), next_moment: 2.5, next_task: 1 }
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.cast.characters.iter().position(|character| character.id == id)
    }

    pub fn random_offset(&mut self) -> usize {
        self.rng.index(self.actors.len())
    }

    pub fn status(&self, actor: usize) -> Status {
        let state = &self.actors[actor];
        if self.agents.is_working(actor) {
            Status::Busy
        } else if state.bubble.is_some() || state.task.as_ref().is_some_and(|task| !task.homeward) {
            Status::Playing
        } else {
            Status::Available
        }
    }

    pub fn is_at_desk(&self, actor: usize) -> bool {
        let desk = self.layout.desks[self.cast.characters[actor].desk];
        self.actors[actor].path.is_empty() && self.actors[actor].pos.distance(desk.seat()) < 0.05
    }

    pub fn say(&mut self, actor: usize, text: String) {
        let until = self.now + reading_time(&text);
        self.actors[actor].bubble = Some(Bubble { text, until });
    }

    pub fn say_something(&mut self, actor: usize) {
        if let Some(line) = self.rng.pick(&self.cast.characters[actor].idle).cloned() {
            self.say(actor, line);
        }
    }

    pub fn say_ask(&mut self, actor: usize) {
        if let Some(line) = self.rng.pick(&self.cast.characters[actor].ask).cloned() {
            self.say(actor, line);
        }
    }

    pub fn site(&self, actor: usize) -> usize {
        site_of(self.layout.desks[self.cast.characters[actor].desk].seat()).unwrap_or_default()
    }

    pub fn act(&mut self, actor: usize, action: usize) -> bool {
        let Some(action) = self.cast.characters[actor].actions.get(action).cloned() else {
            return false;
        };
        let line = self.rng.pick(&action.lines).cloned();
        let duration = line.as_deref().map_or(5.0, reading_time).max(5.5) + 1.0;
        let task = match self.layout.place(&action.place).copied().filter(|place| site_of(place.pos) == Some(self.site(actor))) {
            Some(place) => self.task_at(actor, place, action.anim, duration),
            None => self.task_at_desk(actor, action.anim, duration),
        };
        self.begin(actor, Task { prop: action.prop, line, ..task })
    }

    pub fn walk_to_place(&mut self, actor: usize, place: &str) -> bool {
        let Some(place) = self.layout.place(place).copied().filter(|place| site_of(place.pos) == Some(self.site(actor))) else {
            return false;
        };
        let task = self.task_at(actor, place, Anim::Stand, 3.0);
        self.begin(actor, task)
    }

    pub fn walk_to_point(&mut self, actor: usize, point: Vec2) -> bool {
        if site_of(point) != Some(self.site(actor)) {
            return false;
        }
        let target = self.layout.nearest_free(point, &self.claimed(actor));
        let yaw = yaw_towards(self.actors[actor].pos, target);
        let task = Task { target, yaw, ..self.task_at_desk(actor, Anim::Stand, 3.0) };
        self.begin(actor, Task { seated: false, ..task })
    }

    pub fn go_home(&mut self, actor: usize) -> bool {
        let task = self.task_at_desk(actor, Anim::Stand, 0.0);
        self.begin(actor, Task { homeward: true, ..task })
    }

    pub fn react(&mut self, reactions: Vec<Reaction>) {
        for reaction in reactions {
            match reaction {
                Reaction::Started(actor) => {
                    self.react_line(actor, |character| &character.start);
                    if !self.is_at_desk(actor) {
                        self.go_home(actor);
                    }
                }
                Reaction::Finished(actor) => {
                    self.react_line(actor, |character| &character.done);
                    if self.is_at_desk(actor) {
                        let task = self.task_at_desk(actor, Anim::Cheer, 2.6);
                        self.begin(actor, Task { seated: false, ..task });
                    }
                }
                Reaction::Failed(actor) => {
                    let quiet = self.actors[actor].bubble.is_none();
                    if quiet {
                        self.react_line(actor, |character| &character.fail);
                    }
                }
                Reaction::Stopped(_) | Reaction::Released(_) => {}
            }
        }
    }

    fn react_line(&mut self, actor: usize, lines: impl Fn(&crate::cast::Character) -> &Vec<String>) {
        if let Some(line) = self.rng.pick(lines(&self.cast.characters[actor])).cloned() {
            self.say(actor, line);
        }
    }

    fn claimed(&self, except: usize) -> Vec<Vec2> {
        self.actors
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != except)
            .map(|(_, actor)| actor.task.as_ref().map_or(actor.pos, |task| task.target))
            .collect()
    }

    fn task_at(&mut self, actor: usize, place: Place, anim: Anim, duration: f64) -> Task {
        let target = self.layout.nearest_free(place.pos, &self.claimed(actor));
        let exact = target == place.pos;
        let yaw = if exact { place.yaw } else { yaw_towards(target, place.pos) };
        Task { target, yaw, seated: place.seated && exact, ..self.task_at_desk(actor, anim, duration) }
    }

    fn task_at_desk(&mut self, actor: usize, anim: Anim, duration: f64) -> Task {
        let desk = self.layout.desks[self.cast.characters[actor].desk];
        self.next_task += 1;
        Task {
            id: self.next_task,
            target: desk.seat(),
            yaw: desk.yaw,
            seated: !desk.standing,
            anim,
            prop: Prop::None,
            line: None,
            duration,
            ends: None,
            homeward: false,
        }
    }

    fn begin(&mut self, actor: usize, task: Task) -> bool {
        let Some(path) = self.layout.path(self.actors[actor].pos, task.target) else {
            return false;
        };
        let state = &mut self.actors[actor];
        let already_there = state.pos.distance(task.target) < 0.03;
        state.path = if already_there { Vec::new() } else { path };
        state.task = Some(task);
        state.prop = Prop::None;
        true
    }

    pub fn update(&mut self, dt: f32) {
        self.now += dt as f64;
        for index in 0..self.actors.len() {
            self.update_actor(index, dt);
        }
        self.update_chats();
        if self.now >= self.next_moment {
            let gap = if self.lively { self.rng.range(4.0, 9.0) } else { self.rng.range(20.0, 45.0) };
            self.next_moment = self.now + gap as f64;
            self.office_life();
        }
    }

    fn update_actor(&mut self, index: usize, dt: f32) {
        let now = self.now;
        let working = self.agents.is_working(index);
        let at_desk = self.is_at_desk(index);
        let actor = &mut self.actors[index];
        if actor.bubble.as_ref().is_some_and(|bubble| now >= bubble.until) {
            actor.bubble = None;
        }
        let mut facing = None;
        let mut anim = if working && at_desk { Anim::Type } else { Anim::Stand };
        let mut arrival_line = None;
        let mut head_home = false;
        if !actor.path.is_empty() {
            anim = Anim::Walk;
            actor.seated = false;
            let mut travel = WALK_SPEED * dt;
            while travel > 0.0 && !actor.path.is_empty() {
                let next = actor.path[0];
                let gap = actor.pos.distance(next);
                facing = (gap > 0.01).then(|| yaw_towards(actor.pos, next)).or(facing);
                if gap <= travel {
                    actor.pos = next;
                    actor.path.remove(0);
                    travel -= gap;
                } else {
                    actor.pos += (next - actor.pos) / gap * travel;
                    travel = 0.0;
                }
            }
        } else if let Some(task) = &mut actor.task {
            facing = Some(task.yaw);
            match task.ends {
                None => {
                    task.ends = Some(now + task.duration);
                    actor.seated = task.seated;
                    actor.prop = task.prop;
                    anim = task.anim;
                    arrival_line = task.line.take();
                }
                Some(ends) if now >= ends => {
                    let homeward = task.homeward;
                    actor.task = None;
                    actor.prop = Prop::None;
                    actor.wander_until = now + self.rng.range(8.0, 18.0) as f64;
                    if at_desk {
                        actor.seated = !self.layout.desks[self.cast.characters[index].desk].standing;
                    }
                    head_home = working && !at_desk && !homeward;
                }
                Some(_) => anim = task.anim,
            }
        } else if !at_desk && (working || now >= actor.wander_until) {
            head_home = true;
        }
        if actor.asking && actor.path.is_empty() {
            anim = Anim::RaiseHand;
        }
        if anim != actor.anim {
            actor.anim = anim;
            actor.anim_since = now;
        }
        if let Some(goal) = facing {
            let gap = (goal - actor.yaw + PI).rem_euclid(TAU) - PI;
            actor.yaw += gap * (1.0 - (-dt * 12.0).exp());
            actor.settling = gap.abs() > 0.01;
        } else {
            actor.settling = false;
        }
        let target = Pose::of(anim, (now - actor.anim_since) as f32, actor.seated);
        let moving = actor.pose.approach(target, 1.0 - (-dt * 14.0).exp());
        actor.settling |= moving && (anim.is_still() || now - actor.anim_since < 0.7);
        if let Some(line) = arrival_line {
            self.say(index, line);
        }
        if head_home {
            self.go_home(index);
        }
    }

    fn update_chats(&mut self) {
        let mut chats = std::mem::take(&mut self.chats);
        chats.retain_mut(|chat| {
            let [visitor, host] = chat.speakers;
            let still_visiting = self.actors[visitor].task.as_ref().is_some_and(|task| task.id == chat.task);
            if !still_visiting || self.agents.is_working(host) || self.agents.is_working(visitor) {
                return false;
            }
            if self.actors[visitor].is_walking() || self.now < chat.next {
                return true;
            }
            let Some(line) = chat.lines.get(chat.spoken).cloned() else {
                return false;
            };
            let speaker = chat.speakers[chat.spoken % 2];
            chat.next = self.now + reading_time(&line) * 0.85;
            chat.spoken += 1;
            self.actors[chat.speakers[chat.spoken % 2]].bubble = None;
            self.say(speaker, line);
            true
        });
        self.chats = chats;
    }

    fn office_life(&mut self) {
        let chatting: Vec<usize> = self.chats.iter().flat_map(|chat| chat.speakers).collect();
        let free: Vec<usize> = (0..self.actors.len())
            .filter(|&index| self.status(index) == Status::Available && !chatting.contains(&index))
            .collect();
        let on_the_move = self.actors.iter().filter(|actor| actor.task.is_some()).count();
        let Some(&anyone) = self.rng.pick(&free) else {
            return;
        };
        let star = free.iter().copied().find(|&index| self.rng.unit() < self.cast.characters[index].spotlight);
        let actor = star.unwrap_or(anyone);
        let roll = self.rng.unit();
        if !self.lively || on_the_move >= 4 || roll < 0.45 {
            self.say_something(actor);
        } else if roll < 0.8 {
            let action = self.rng.index(self.cast.characters[actor].actions.len());
            self.act(actor, action);
        } else {
            self.start_chat(&free);
        }
    }

    fn start_chat(&mut self, free: &[usize]) {
        let ready: Vec<([usize; 2], Vec<String>)> = self
            .cast
            .banter
            .iter()
            .filter_map(|banter| Some(([self.find(&banter.a)?, self.find(&banter.b)?], banter.lines.clone())))
            .filter(|(pair, _)| pair.iter().all(|actor| free.contains(actor)) && self.site(pair[0]) == self.site(pair[1]))
            .collect();
        let Some((speakers, lines)) = self.rng.pick(&ready).cloned() else {
            return;
        };
        let host = self.actors[speakers[1]].pos;
        let target = self.layout.nearest_free(host + Vec2::new(0.4, 0.6), &self.claimed(speakers[0]));
        let duration = lines.iter().map(|line| reading_time(line)).sum::<f64>();
        let base = self.task_at_desk(speakers[0], Anim::Talk, duration);
        let id = base.id;
        if self.begin(speakers[0], Task { target, yaw: yaw_towards(target, host), seated: false, ..base }) {
            self.chats.push(Chat { speakers, task: id, lines, spoken: 0, next: 0.0 });
        }
    }

    pub fn pace(&self) -> Pace {
        self.actors
            .iter()
            .map(|actor| {
                if actor.is_walking() || actor.settling || actor.task.as_ref().is_some_and(|task| task.ends.is_none()) {
                    Pace::Lively
                } else if actor.anim == Anim::Type {
                    Pace::Gentle
                } else if actor.anim.is_still() {
                    Pace::Still
                } else {
                    Pace::Lively
                }
            })
            .max()
            .unwrap_or(Pace::Still)
    }

    pub fn next_change(&self) -> f64 {
        let mut next = self.next_moment;
        for (index, actor) in self.actors.iter().enumerate() {
            if let Some(bubble) = &actor.bubble {
                next = next.min(bubble.until);
            }
            match &actor.task {
                Some(task) => next = next.min(task.ends.unwrap_or(self.now)),
                None if !self.is_at_desk(index) => next = next.min(actor.wander_until),
                None => {}
            }
        }
        self.chats.iter().fold(next, |next, chat| next.min(chat.next.max(self.now)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payload::parse;
    use serde_json::json;

    fn world() -> World {
        let mut world = World::new(Cast::built_in(), Layout::new(), Rng::new(9));
        world.next_moment = f64::MAX;
        world
    }

    fn run(world: &mut World, seconds: f32) {
        (0..(seconds * 30.0) as u32).for_each(|_| world.update(1.0 / 30.0));
    }

    fn signal(world: &mut World, name: &str) {
        let event = parse("claude", &json!({"hook_event_name": name, "session_id": "s", "cwd": "/w"})).unwrap();
        let reserved = vec![None; world.actors.len()];
        let reactions = world.agents.apply(&event, world.now, &reserved, 5);
        world.react(reactions);
    }

    #[test]
    fn quiet_office_needs_no_frames() {
        let mut world = world();
        run(&mut world, 1.0);
        assert_eq!(world.pace(), Pace::Still);
        assert!((0..world.actors.len()).all(|actor| world.status(actor) == Status::Available));
    }

    #[test]
    fn busy_character_does_the_action_then_returns_and_stays_red() {
        let mut world = world();
        signal(&mut world, "UserPromptSubmit");
        assert_eq!(world.status(5), Status::Busy);
        assert!(world.walk_to_place(5, "coffee"));
        run(&mut world, 2.0);
        assert!(!world.is_at_desk(5));
        assert_eq!(world.status(5), Status::Busy);
        run(&mut world, 40.0);
        assert!(world.is_at_desk(5));
        assert_eq!(world.status(5), Status::Busy);
        assert_eq!(world.pace(), Pace::Gentle);
        signal(&mut world, "Stop");
        run(&mut world, 20.0);
        assert_eq!(world.status(5), Status::Available);
    }

    #[test]
    fn every_action_turns_yellow_and_ends_at_home() {
        let actor_count = world().actors.len();
        for actor in 0..actor_count {
            for action in 0..world().cast.characters[actor].actions.len() {
                let mut world = world();
                assert!(world.act(actor, action));
                run(&mut world, 0.2);
                assert_eq!(world.status(actor), Status::Playing);
                run(&mut world, 75.0);
                assert_eq!(world.status(actor), Status::Available);
                assert!(world.is_at_desk(actor), "{actor} {action}");
            }
        }
    }

    #[test]
    fn a_lively_hour_never_panics() {
        let mut world = World::new(Cast::built_in(), Layout::new(), Rng::new(3));
        run(&mut world, 3600.0);
    }
}
