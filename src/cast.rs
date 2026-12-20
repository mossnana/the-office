use crate::config;
use crate::layout::Layout;
use crate::pose::{Anim, Prop};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Deserialize)]
pub struct Cast {
    pub company: String,
    pub characters: Vec<Character>,
    #[serde(default)]
    pub banter: Vec<Banter>,
}

#[derive(Clone, Deserialize)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub role: String,
    pub desk: usize,
    #[serde(default)]
    pub spotlight: f32,
    pub look: Look,
    pub idle: Vec<String>,
    pub start: Vec<String>,
    pub done: Vec<String>,
    pub fail: Vec<String>,
    pub ask: Vec<String>,
    pub actions: Vec<Action>,
}

impl Character {
    pub fn first_name(&self) -> &str {
        self.name.split(' ').next().unwrap_or(&self.name)
    }
}

#[derive(Clone, Deserialize)]
pub struct Look {
    pub skin: String,
    pub hair: String,
    pub hair_style: String,
    pub top: String,
    pub accent: String,
    pub bottom: String,
    pub outfit: String,
    #[serde(default)]
    pub extras: Vec<String>,
    pub height: f32,
    pub width: f32,
}

#[derive(Clone, Deserialize)]
pub struct Action {
    pub label: String,
    pub place: String,
    pub anim: Anim,
    #[serde(default)]
    pub prop: Prop,
    pub lines: Vec<String>,
}

#[derive(Clone, Deserialize)]
pub struct Banter {
    pub a: String,
    pub b: String,
    pub lines: Vec<String>,
}

impl Cast {
    pub fn built_in() -> Self {
        serde_json::from_str(include_str!("../assets/cast.json")).expect("built-in cast is valid")
    }

    pub fn load(layout: &Layout) -> Self {
        let path = config::data_dir().join("cast.json");
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::built_in();
        };
        let parsed = serde_json::from_slice::<Cast>(&bytes).map_err(|error| error.to_string());
        match parsed.and_then(|cast| cast.validate(layout).map(|()| cast)) {
            Ok(cast) => cast,
            Err(error) => {
                eprintln!("ignoring {}: {error}", path.display());
                Self::built_in()
            }
        }
    }

    pub fn validate(&self, layout: &Layout) -> Result<(), String> {
        if self.characters.is_empty() || self.characters.len() > layout.desks.len() {
            return Err(format!("the cast needs 1 to {} characters", layout.desks.len()));
        }
        let mut ids = HashSet::new();
        let mut desks = HashSet::new();
        for character in &self.characters {
            if !ids.insert(&character.id) {
                return Err(format!("duplicate character id {}", character.id));
            }
            if character.desk >= layout.desks.len() || !desks.insert(character.desk) {
                return Err(format!("{} has an invalid or shared desk", character.id));
            }
            for action in &character.actions {
                if action.place != "desk" && layout.place(&action.place).is_none() {
                    return Err(format!("{} uses unknown place {}", character.id, action.place));
                }
            }
        }
        for banter in &self.banter {
            if !ids.contains(&banter.a) || !ids.contains(&banter.b) || banter.a == banter.b {
                return Err(format!("banter between {} and {} is invalid", banter.a, banter.b));
            }
        }
        Ok(())
    }
}
