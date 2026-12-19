use serde::Deserialize;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anim {
    Stand,
    Walk,
    Type,
    Wave,
    Dance,
    Drink,
    Point,
    Cheer,
    Think,
    Stretch,
    Magic,
    Sniff,
    Whistle,
    Read,
    Water,
    Juggle,
    Paddle,
    Sleep,
    Present,
    Phone,
    Conduct,
    Lift,
    Inspect,
    Bow,
    Talk,
    RaiseHand,
}

impl Anim {
    pub fn is_still(self) -> bool {
        matches!(self, Anim::Stand | Anim::Think | Anim::Read | Anim::Sleep | Anim::Phone)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Prop {
    #[default]
    None,
    Mug,
    Paper,
    Phone,
    Can,
    Cards,
    Paddle,
    Box,
    Dundie,
    Jello,
    Pretzel,
    Chili,
    Cat,
    Candle,
}

pub const PROPS: [Prop; 13] = [
    Prop::Mug,
    Prop::Paper,
    Prop::Phone,
    Prop::Can,
    Prop::Cards,
    Prop::Paddle,
    Prop::Box,
    Prop::Dundie,
    Prop::Jello,
    Prop::Pretzel,
    Prop::Chili,
    Prop::Cat,
    Prop::Candle,
];

#[derive(Clone, Copy, Default, Debug)]
pub struct Arm {
    pub forward: f32,
    pub out: f32,
    pub elbow: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Leg {
    pub forward: f32,
    pub knee: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Pose {
    pub lift: f32,
    pub lean: f32,
    pub twist: f32,
    pub sway: f32,
    pub nod: f32,
    pub turn: f32,
    pub tilt: f32,
    pub left: Arm,
    pub right: Arm,
    pub left_leg: Leg,
    pub right_leg: Leg,
}

fn arm(forward: f32, out: f32, elbow: f32) -> Arm {
    Arm { forward, out, elbow }
}

impl Pose {
    fn values(&mut self) -> [&mut f32; 17] {
        [
            &mut self.lift,
            &mut self.lean,
            &mut self.twist,
            &mut self.sway,
            &mut self.nod,
            &mut self.turn,
            &mut self.tilt,
            &mut self.left.forward,
            &mut self.left.out,
            &mut self.left.elbow,
            &mut self.right.forward,
            &mut self.right.out,
            &mut self.right.elbow,
            &mut self.left_leg.forward,
            &mut self.left_leg.knee,
            &mut self.right_leg.forward,
            &mut self.right_leg.knee,
        ]
    }

    pub fn approach(&mut self, mut target: Pose, amount: f32) -> bool {
        let mut moving = false;
        for (value, goal) in self.values().into_iter().zip(target.values()) {
            let gap = *goal - *value;
            if gap.abs() < 0.004 {
                *value = *goal;
            } else {
                *value += gap * amount;
                moving = true;
            }
        }
        moving
    }

    pub fn of(anim: Anim, t: f32, seated: bool) -> Pose {
        let mut pose = Pose { left: arm(0.05, 0.1, 0.15), right: arm(0.05, 0.1, 0.15), ..Default::default() };
        if seated {
            pose.lift = -0.16;
            pose.left_leg = Leg { forward: 1.25, knee: 1.25 };
            pose.right_leg = Leg { forward: 1.25, knee: 1.25 };
            pose.left = arm(0.55, 0.08, 0.7);
            pose.right = arm(0.55, 0.08, 0.7);
        }
        let wave = |speed: f32| (t * speed).sin();
        match anim {
            Anim::Stand => {}
            Anim::Walk => {
                let stride = wave(9.0);
                pose.lift = -0.02 + 0.025 * (t * 18.0).cos();
                pose.lean = 0.06;
                pose.sway = 0.04 * stride;
                pose.left = arm(-0.55 * stride, 0.1, 0.35);
                pose.right = arm(0.55 * stride, 0.1, 0.35);
                pose.left_leg = Leg { forward: 0.6 * stride, knee: (-(t * 9.0).cos()).max(0.0) * 0.7 };
                pose.right_leg = Leg { forward: -0.6 * stride, knee: (t * 9.0).cos().max(0.0) * 0.7 };
            }
            Anim::Type => {
                pose.lean = 0.1;
                pose.nod = 0.12 + 0.04 * wave(1.3);
                pose.left = arm(1.0 + 0.07 * wave(11.0), 0.0, 0.95);
                pose.right = arm(1.0 + 0.07 * wave(13.0), 0.0, 0.95);
            }
            Anim::Wave => {
                pose.right = arm(0.2, 2.5 + 0.1 * wave(8.0), 0.3 + 0.4 * wave(8.0));
                pose.tilt = 0.12;
            }
            Anim::Dance => {
                pose.lift += 0.04 * (t * 12.0).sin().abs();
                pose.sway = 0.16 * wave(6.0);
                pose.twist = 0.35 * wave(3.0);
                pose.tilt = -0.15 * wave(6.0);
                pose.left = arm(1.0 + 0.7 * wave(6.0), 0.7, 1.1);
                pose.right = arm(1.0 - 0.7 * wave(6.0), 0.7, 1.1);
                if !seated {
                    pose.left_leg = Leg { forward: 0.35 * wave(6.0).max(0.0), knee: 0.7 * wave(6.0).max(0.0) };
                    pose.right_leg = Leg { forward: 0.35 * (-wave(6.0)).max(0.0), knee: 0.7 * (-wave(6.0)).max(0.0) };
                }
            }
            Anim::Drink => {
                let sip = (wave(1.6) * 2.0).clamp(0.0, 1.0);
                pose.right = arm(0.75 + 0.75 * sip, 0.05, 1.2 + 0.7 * sip);
                pose.nod = -0.18 * sip;
            }
            Anim::Point => {
                pose.right = arm(1.45 + 0.08 * wave(5.0), 0.1, 0.05);
                pose.left = arm(-0.1, 0.55, 1.3);
                pose.lean = 0.06;
            }
            Anim::Cheer => {
                pose.lift += 0.09 * (t * 8.0).sin().abs();
                pose.left = arm(0.1, 2.7 + 0.2 * wave(16.0), 0.2);
                pose.right = arm(0.1, 2.7 - 0.2 * wave(16.0), 0.2);
                pose.nod = -0.2;
            }
            Anim::Think => {
                pose.right = arm(0.85, -0.15, 2.0);
                pose.left = arm(0.55, -0.2, 1.4);
                pose.tilt = 0.14;
                pose.nod = -0.08;
            }
            Anim::Stretch => {
                let side = wave(1.5);
                pose.sway = 0.3 * side;
                pose.left = arm(0.0, 2.9, 0.1);
                pose.right = arm(0.0, 2.9, 0.1);
            }
            Anim::Magic => {
                pose.left = arm(0.9, 0.35, 1.2 + 0.3 * wave(7.0));
                pose.right = arm(1.1 + 0.25 * wave(3.5), 0.3, 0.9 + 0.4 * wave(7.0));
                pose.turn = 0.25 * wave(1.6);
            }
            Anim::Sniff => {
                let near = (wave(2.2) * 2.0).clamp(0.0, 1.0);
                pose.right = arm(1.2 + 0.3 * near, -0.1, 1.5 + 0.35 * near);
                pose.nod = 0.15 - 0.3 * near;
            }
            Anim::Whistle => {
                pose.right = arm(1.45, -0.15, 1.9);
                pose.left = arm(0.2, 1.5 + 0.15 * wave(14.0), 0.2);
                pose.lean = 0.08 * wave(10.0).abs();
            }
            Anim::Read => {
                pose.left = arm(0.9, -0.1, 1.0);
                pose.right = arm(0.9, -0.1, 1.0);
                pose.nod = 0.28;
            }
            Anim::Water => {
                pose.right = arm(1.2 + 0.08 * wave(3.0), 0.1, 0.35);
                pose.lean = 0.14;
                pose.nod = 0.2;
            }
            Anim::Juggle => {
                pose.left = arm(0.8 + 0.35 * wave(9.0), 0.2, 1.1);
                pose.right = arm(0.8 - 0.35 * wave(9.0), 0.2, 1.1);
                pose.nod = -0.25;
            }
            Anim::Paddle => {
                pose.right = arm(0.9 + 0.3 * wave(5.0), 0.7 + 0.5 * wave(5.0), 0.8);
                pose.twist = 0.35 * wave(5.0);
                pose.lean = 0.18;
                pose.sway = 0.08 * wave(2.5);
            }
            Anim::Sleep => {
                pose.lean = -0.22;
                pose.nod = 0.45;
                pose.tilt = 0.3;
                pose.left = arm(0.35, -0.1, 1.2);
                pose.right = arm(0.35, -0.1, 1.2);
            }
            Anim::Present => {
                pose.right = arm(0.9, 1.0 + 0.35 * wave(2.4), 0.4);
                pose.left = arm(0.5 + 0.3 * wave(3.1), 0.25, 1.1);
                pose.turn = 0.3 * wave(1.2);
            }
            Anim::Phone => {
                pose.right = arm(0.7, 0.5, 2.25);
                pose.tilt = -0.16;
            }
            Anim::Conduct => {
                pose.left = arm(1.2, 0.5 + 0.4 * wave(6.0), 0.6);
                pose.right = arm(1.2, 0.5 + 0.4 * wave(6.0), 0.6 + 0.3 * wave(12.0));
                pose.nod = 0.08 * wave(6.0);
            }
            Anim::Lift => {
                let heave = wave(1.8);
                pose.lean = 0.25 - 0.2 * heave;
                pose.left = arm(1.0 + 0.2 * heave, -0.02, 0.5);
                pose.right = arm(1.0 + 0.2 * heave, -0.02, 0.5);
            }
            Anim::Inspect => {
                pose.lean = 0.35 + 0.05 * wave(1.4);
                pose.turn = 0.3 * wave(1.1);
                pose.right = arm(1.0, 0.0, 0.8 + 0.2 * wave(3.0));
                pose.left = arm(-0.3, 0.15, 0.9);
            }
            Anim::Bow => {
                let depth = (1.0 - (t * PI * 0.5).cos()) * 0.5;
                pose.lean = 0.95 * depth;
                pose.nod = 0.3 * depth;
                pose.right = arm(0.7, -0.2, 1.4);
                pose.left = arm(-0.4, 0.7, 0.2);
            }
            Anim::Talk => {
                pose.right = arm(0.6 + 0.2 * wave(4.0), 0.25, 1.1 + 0.3 * wave(5.0));
                pose.nod = 0.06 * wave(6.0);
            }
            Anim::RaiseHand => {
                pose.right = arm(0.1, 2.85 + 0.12 * wave(6.0), 0.1);
                pose.nod = -0.1;
            }
        }
        pose
    }
}
