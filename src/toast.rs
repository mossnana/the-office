use crate::agents::{Agents, Job, Reaction};
use crate::cast::Character;
use crate::payload::{AgentEvent, Signal};
use crate::ui::{GREEN, INK, RED, SOFT, YELLOW};
use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, FontId, Id, Pos2, Rect, RichText, Stroke, StrokeKind, TextureHandle, pos2, vec2};

const WIDTH: f32 = 0.6;
const HEIGHT: f32 = 0.2;
const BOTTOM_GAP: f32 = 16.0;
const STACK_STEP: f32 = 9.0;
const MAX_BEHIND: usize = 3;
const RISE_SECONDS: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Started,
    Finished,
    Failed,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Started => "New job",
            Kind::Finished => "Job done",
            Kind::Failed => "Job failed",
        }
    }

    fn color(self) -> Color32 {
        match self {
            Kind::Started => YELLOW,
            Kind::Finished => GREEN,
            Kind::Failed => RED,
        }
    }

    pub fn lines(self, character: &Character) -> &[String] {
        match self {
            Kind::Started => &character.start,
            Kind::Finished => &character.done,
            Kind::Failed => &character.fail,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    pub kind: Kind,
    pub actor: usize,
    pub source: String,
    pub project: String,
}

impl News {
    fn of(kind: Kind, actor: usize, job: &Job) -> Option<Self> {
        (!job.is_helper()).then(|| Self { kind, actor, source: job.source.clone(), project: job.project() })
    }
}

pub struct Toast {
    pub news: News,
    pub name: String,
    pub line: String,
    pub portrait: Option<TextureHandle>,
    pub shown_at: f64,
}

pub fn news(event: &AgentEvent, before: Option<&Job>, reactions: &[Reaction], agents: &Agents) -> Vec<News> {
    reactions
        .iter()
        .filter_map(|reaction| match (*reaction, event.signal) {
            (Reaction::Started(actor), _) => News::of(Kind::Started, actor, agents.job_of(actor)?),
            (Reaction::Finished(actor), Signal::TurnDone) => News::of(Kind::Finished, actor, before?),
            (Reaction::Failed(actor), Signal::TurnFailed) => News::of(Kind::Failed, actor, before?),
            _ => None,
        })
        .collect()
}

pub fn reserved_height(screen: Rect, count: usize) -> f32 {
    if count == 0 { 0.0 } else { screen.height() * HEIGHT + BOTTOM_GAP + STACK_STEP * (count - 1).min(MAX_BEHIND) as f32 }
}

fn card_rect(screen: Rect, depth: usize, age: f64) -> Rect {
    let size = vec2(screen.width() * WIDTH - depth as f32 * 16.0, screen.height() * HEIGHT);
    let remaining = 1.0 - (age / RISE_SECONDS).clamp(0.0, 1.0) as f32;
    let hidden = remaining * remaining * (size.y + BOTTOM_GAP);
    let bottom = screen.bottom() - BOTTOM_GAP - depth as f32 * STACK_STEP + hidden;
    Rect::from_min_size(pos2(screen.center().x - size.x * 0.5, bottom - size.y), size)
}

fn paint_box(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect.translate(vec2(0.0, 4.0)), 6.0, Color32::from_black_alpha(60));
    painter.rect(rect, 6.0, Color32::WHITE, Stroke::new(3.0, INK), StrokeKind::Inside);
    painter.rect_stroke(rect.shrink(6.0), 3.0, Stroke::new(1.0, INK), StrokeKind::Inside);
}

fn paint_text(painter: &egui::Painter, at: Pos2, width: f32, rows: usize, text: String, size: f32, color: Color32) -> f32 {
    let mut job = LayoutJob::simple(text, FontId::proportional(size), color, width);
    job.wrap = TextWrapping { max_width: width, max_rows: rows, ..Default::default() };
    let galley = painter.layout_job(job);
    let bottom = at.y + galley.size().y;
    painter.galley(at, galley, color);
    bottom
}

pub fn show(ctx: &egui::Context, toasts: &mut Vec<Toast>, now: f64) {
    let Some(front) = toasts.first() else {
        return;
    };
    let screen = ctx.content_rect();
    let rects: Vec<Rect> = toasts.iter().take(MAX_BEHIND + 1).enumerate().map(|(depth, toast)| card_rect(screen, depth, now - toast.shown_at)).collect();
    if toasts.iter().take(MAX_BEHIND + 1).any(|toast| now - toast.shown_at < RISE_SECONDS) {
        ctx.request_repaint();
    }
    let rect = rects[0];
    let covered = rects.iter().fold(rect, |all, next| all.union(*next));
    let acknowledged = egui::Area::new(Id::unique("toasts"))
        .fixed_pos(covered.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.allocate_rect(covered, egui::Sense::click());
            rects.iter().rev().for_each(|rect| paint_box(ui.painter(), *rect));

            let inner = rect.shrink(14.0);
            let scale = (rect.height() / 160.0).clamp(0.75, 1.6);
            let frame = Rect::from_min_size(inner.min, egui::Vec2::splat(inner.height()));
            ui.painter().rect_filled(frame, 3.0, Color32::from_rgb(226, 236, 244));
            if let Some(portrait) = &front.portrait {
                let pixels = portrait.resolution_vec2();
                let face = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, (pixels.x / pixels.y).min(1.0)));
                ui.painter().image(portrait.id(), frame.shrink(3.0), face, Color32::WHITE);
            }
            ui.painter().rect_stroke(frame, 3.0, Stroke::new(2.0, INK), StrokeKind::Inside);

            let button_size = vec2(104.0, 30.0) * scale.min(1.2);
            let button_rect = Rect::from_min_size(inner.max - button_size, button_size);
            let left = frame.right() + 14.0;
            let width = inner.right() - left;
            let mut top = inner.top();
            let waiting = toasts.len() - 1;
            if waiting > 0 {
                let font = FontId::proportional(12.0 * scale);
                ui.painter().text(inner.right_top(), egui::Align2::RIGHT_TOP, format!("+{waiting} more"), font, SOFT);
            }
            top = paint_text(ui.painter(), pos2(left, top), width - 80.0 * scale, 1, front.name.clone(), 19.0 * scale, INK);
            let radius = 5.0 * scale;
            let heading = format!("{}: {} ({})", front.news.kind.label(), front.news.project, front.news.source);
            ui.painter().circle_filled(pos2(left + radius, top + 10.0 * scale), radius, front.news.kind.color());
            let indent = radius * 2.0 + 6.0;
            top = paint_text(ui.painter(), pos2(left + indent, top + 2.0 * scale), width - indent, 1, heading, 14.0 * scale, INK);
            top += 6.0 * scale;
            let line_size = 15.0 * scale;
            let rows = (((inner.bottom() - top) / (line_size * 1.3)) as usize).max(1);
            paint_text(ui.painter(), pos2(left, top), width - button_size.x - 12.0, rows, front.line.clone(), line_size, SOFT);

            let label = RichText::new("Got it").size(14.0 * scale).color(Color32::WHITE).strong();
            ui.put(button_rect, egui::Button::new(label).fill(INK).corner_radius(4)).clicked()
        })
        .inner;
    if acknowledged {
        toasts.remove(0);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::payload::parse;
    use serde_json::json;

    fn send(agents: &mut Agents, name: &str, session: &str, helper: &str) -> Vec<(Kind, usize, String)> {
        let payload = json!({"hook_event_name": name, "session_id": session, "agent_id": helper, "agent_type": "Explore", "cwd": format!("/work/{session}")});
        let event = parse("claude", &payload).unwrap();
        let before = agents.jobs.iter().find(|job| job.key == event.key()).cloned();
        let reactions = agents.apply(&event, 0.0, &[None, None], 0);
        news(&event, before.as_ref(), &reactions, agents).into_iter().map(|news| (news.kind, news.actor, news.project)).collect()
    }

    #[test]
    fn a_job_is_announced_once_when_it_starts_and_once_when_it_ends() {
        let mut agents = Agents::default();
        assert_eq!(send(&mut agents, "UserPromptSubmit", "a", ""), [(Kind::Started, 0, "a".into())]);
        assert!(send(&mut agents, "PreToolUse", "a", "").is_empty());
        assert!(send(&mut agents, "PostToolUseFailure", "a", "").is_empty());
        assert_eq!(send(&mut agents, "Stop", "a", ""), [(Kind::Finished, 0, "a".into())]);
        assert!(send(&mut agents, "Stop", "a", "").is_empty());
        send(&mut agents, "UserPromptSubmit", "a", "");
        assert_eq!(send(&mut agents, "StopFailure", "a", ""), [(Kind::Failed, 0, "a".into())]);
    }

    #[test]
    fn helpers_are_not_announced() {
        let mut agents = Agents::default();
        send(&mut agents, "UserPromptSubmit", "a", "");
        assert!(send(&mut agents, "SubagentStart", "a", "h").is_empty());
        assert!(send(&mut agents, "SubagentStop", "a", "h").is_empty());
    }

    #[test]
    fn a_waiting_job_is_announced_when_it_takes_over_a_character() {
        let mut agents = Agents::default();
        send(&mut agents, "UserPromptSubmit", "a", "");
        send(&mut agents, "UserPromptSubmit", "b", "");
        assert!(send(&mut agents, "UserPromptSubmit", "c", "").is_empty());
        assert_eq!(send(&mut agents, "Stop", "a", ""), [(Kind::Finished, 0, "a".into()), (Kind::Started, 0, "c".into())]);
    }

    #[test]
    fn cards_take_the_requested_share_of_the_screen() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let card = card_rect(screen, 0, 1.0);
        assert!((card.size() - vec2(768.0, 160.0)).length() < 0.01);
        assert!(card_rect(screen, 0, 0.0).top() >= screen.bottom());
    }

    fn toast(name: &str) -> Toast {
        let news = News { kind: Kind::Finished, actor: 0, source: "claude".into(), project: "shop".into() };
        Toast { news, name: name.into(), line: "Done.".into(), portrait: None, shown_at: 0.0 }
    }

    fn click(ctx: &egui::Context, toasts: &mut Vec<Toast>, at: Pos2) {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for events in [vec![], vec![egui::Event::PointerMoved(at)], vec![press(true)], vec![press(false)]] {
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            ctx.run_pass(input, |ctx| show(ctx, toasts, 1.0)).textures_delta.clear();
        }
    }

    #[test]
    fn only_the_button_dismisses_the_front_card() {
        let ctx = egui::Context::default();
        let mut toasts = vec![toast("first"), toast("second")];
        let card = card_rect(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)), 0, 1.0);
        click(&ctx, &mut toasts, card.center());
        assert_eq!(toasts.len(), 2);
        click(&ctx, &mut toasts, card.max - vec2(40.0, 28.0));
        assert_eq!(toasts.iter().map(|toast| toast.name.as_str()).collect::<Vec<_>>(), ["second"]);
        click(&ctx, &mut toasts, card.max - vec2(40.0, 28.0));
        assert!(toasts.is_empty());
    }
}
