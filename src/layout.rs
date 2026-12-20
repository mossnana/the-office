use crate::plan::{at, furniture, solids, walls};
pub use crate::plan::{MAIN, SITES, site_of};
pub use crate::plan::{DEPTH, WIDTH};
use glam::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::{FRAC_PI_2, PI};

const CELL: f32 = 0.25;
const COLUMNS: usize = (WIDTH / CELL) as usize;
const ROWS: usize = (DEPTH / CELL) as usize;
const BODY: f32 = 0.17;
const SEAT_GAP: f32 = 1.0;

#[derive(Clone, Copy)]
pub struct Desk {
    pub pos: Vec2,
    pub yaw: f32,
    pub standing: bool,
}

impl Desk {
    pub fn seat(&self) -> Vec2 {
        self.pos - forward(self.yaw) * SEAT_GAP
    }
}

#[derive(Clone, Copy)]
pub struct Place {
    pub id: &'static str,
    pub label: &'static str,
    pub pos: Vec2,
    pub yaw: f32,
    pub seated: bool,
}

#[derive(Clone, Copy)]
struct Block {
    min: Vec2,
    max: Vec2,
}

pub struct Layout {
    pub desks: Vec<Desk>,
    pub places: Vec<Place>,
    walkable: Vec<bool>,
}

pub fn forward(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

pub fn yaw_towards(from: Vec2, to: Vec2) -> f32 {
    let delta = to - from;
    delta.x.atan2(delta.y)
}

fn desk(x: f32, y: f32, yaw: f32) -> Desk {
    Desk { pos: at(x, y), yaw, standing: false }
}

fn remote_desk(x: f32, z: f32) -> Desk {
    Desk { pos: Vec2::new(x, z), yaw: 0.0, standing: false }
}

fn spot(id: &'static str, label: &'static str, x: f32, z: f32, yaw: f32) -> Place {
    Place { id, label, pos: Vec2::new(x, z), yaw, seated: false }
}

fn place(id: &'static str, label: &'static str, x: f32, z: f32, yaw: f32, seated: bool) -> Place {
    Place { id, label, pos: at(x, z), yaw, seated }
}

fn block(x: f32, z: f32, width: f32, depth: f32) -> Block {
    let half = Vec2::new(width, depth) * 0.5;
    let center = Vec2::new(x, z);
    Block { min: center - half, max: center + half }
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout {
    pub fn new() -> Self {
        let desks = vec![
            desk(103.0, 52.0, 0.0),
            desk(52.0, 140.0, -FRAC_PI_2),
            desk(52.0, 182.0, -FRAC_PI_2),
            desk(43.0, 236.0, 0.0),
            desk(76.0, 248.0, -FRAC_PI_2),
            desk(43.0, 260.0, PI),
            desk(140.0, 157.0, 0.0),
            desk(151.0, 190.0, FRAC_PI_2),
            desk(243.0, 190.0, -FRAC_PI_2),
            desk(220.0, 190.0, FRAC_PI_2),
            desk(232.0, 157.0, 0.0),
            remote_desk(17.0, 38.5),
            desk(242.0, 268.0, FRAC_PI_2),
            desk(152.0, 268.0, FRAC_PI_2),
            remote_desk(23.0, 25.0),
            remote_desk(27.0, 25.0),
            remote_desk(31.0, 25.0),
            remote_desk(29.0, 38.5),
            desk(610.0, 278.0, 0.0),
            desk(620.0, 215.0, FRAC_PI_2),
            desk(556.0, 178.0, 0.0),
            remote_desk(23.0, 29.0),
            remote_desk(5.0, 38.5),
            remote_desk(26.0, 29.0),
            remote_desk(40.0, 38.5),
            remote_desk(5.0, 27.0),
            remote_desk(10.0, 27.0),
        ];

        let places = vec![
            place("michael_office", "Michael's office", 130.0, 76.0, PI, false),
            place("dundie_shelf", "Dundie Awards shelf", 138.0, 30.0, PI, false),
            place("conference_a", "Conference table, left", 178.0, 48.0, FRAC_PI_2, false),
            place("conference_b", "Conference table, right", 280.0, 48.0, -FRAC_PI_2, false),
            place("whiteboard", "Task whiteboard", 276.0, 26.0, FRAC_PI_2, false),
            place("coffee", "Coffee maker", 556.0, 34.0, PI, false),
            place("microwave", "Kitchen microwave", 376.0, 152.0, PI, false),
            place("fridge", "Kitchen fridge", 320.0, 160.0, PI, false),
            place("kitchen_table", "Kitchen table", 408.0, 168.0, FRAC_PI_2, false),
            place("cooler", "Water cooler", 282.0, 112.0, FRAC_PI_2, false),
            place("bell", "Manager's door bell", 100.0, 112.0, PI, false),
            place("reception", "Reception desk", 40.0, 116.0, 0.0, false),
            place("entrance", "Front entrance", 28.0, 140.0, FRAC_PI_2, false),
            place("waiting_sofa", "Waiting area sofa", 40.0, 82.0, -FRAC_PI_2, false),
            place("accounting", "Accounting nook", 108.0, 286.0, 0.0, false),
            place("sales_aisle", "Sales bullpen", 182.0, 190.0, 0.3, false),
            place("jim_dwight", "Between Jim & Dwight", 116.0, 174.0, 0.0, false),
            place("creed_corner", "QA corner", 284.0, 270.0, -FRAC_PI_2, false),
            place("copier", "Copier / printer", 276.0, 236.0, FRAC_PI_2, false),
            place("notice", "Safety board", 28.0, 190.0, -FRAC_PI_2, false),
            place("cabinets", "Filing cabinets", 28.0, 210.0, -FRAC_PI_2, false),
            place("window", "Scranton window", 96.0, 14.0, PI, false),
            place("plant", "Office fern", 100.0, 212.0, FRAC_PI_2, false),
            place("annex", "The Annex", 526.0, 190.0, FRAC_PI_2, false),
            place("vending", "Vending machines", 578.0, 32.0, PI, false),
            spot("warehouse_pallet", "Paper box pallet", 3.0, 25.6, PI),
            spot("warehouse_rack", "Warehouse shelves", 7.0, 24.8, PI),
            spot("pallet_jack", "Pallet jack", 12.0, 29.0, 0.0),
            spot("corp_table", "Boardroom table", 30.5, 31.2, PI),
            spot("corp_window", "Skyline window", 26.0, 23.0, PI),
            spot("nashua_lounge", "Nashua sofa", 2.0, 40.6, 0.0),
            spot("utica_lounge", "Utica sofa", 14.0, 40.6, 0.0),
            spot("vance_fridges", "Display fridges", 25.4, 37.0, PI),
            spot("realty_desk", "Client table", 43.5, 39.0, 0.0),
        ];

        let mut blocks: Vec<Block> = desks
            .iter()
            .map(|desk| {
                let along_x = forward(desk.yaw).y.abs() > 0.5;
                let (width, depth) = if along_x { (1.9, 0.8) } else { (0.8, 1.8) };
                block(desk.pos.x, desk.pos.y, width, depth)
            })
            .collect();
        blocks.extend(walls().iter().map(|wall| {
            let center = (wall.from + wall.to) * 0.5;
            let size = (wall.to - wall.from).abs().max(Vec2::splat(0.16));
            block(center.x, center.y, size.x, size.y)
        }));
        blocks.extend(furniture().iter().filter(|item| item.footprint != Vec2::ZERO).map(|item| block(item.pos.x, item.pos.y, item.footprint.x, item.footprint.y)));
        blocks.extend(solids().iter().filter(|solid| solid.blocks).map(|solid| Block { min: solid.min, max: solid.max }));

        let mut walkable = vec![true; COLUMNS * ROWS];
        for (index, cell) in walkable.iter_mut().enumerate() {
            let center = cell_center(index);
            let in_bounds = SITES.iter().any(|site| center.cmpgt(site.min + 0.35).all() && center.cmplt(site.max - 0.35).all());
            let blocked = blocks.iter().any(|b| {
                center.x > b.min.x - BODY
                    && center.x < b.max.x + BODY
                    && center.y > b.min.y - BODY
                    && center.y < b.max.y + BODY
            });
            *cell = in_bounds && !blocked;
        }
        Self { desks, places, walkable }
    }

    pub fn place(&self, id: &str) -> Option<&Place> {
        self.places.iter().find(|place| place.id == id)
    }

    pub fn is_walkable(&self, point: Vec2) -> bool {
        cell_of(point).is_some_and(|cell| self.walkable[cell])
    }

    pub fn nearest_free(&self, point: Vec2, taken: &[Vec2]) -> Vec2 {
        let clear = |spot: Vec2| taken.iter().all(|other| other.distance(spot) > 0.5);
        if clear(point) && self.is_walkable(point) {
            return point;
        }
        (0..self.walkable.len())
            .filter(|&cell| self.walkable[cell])
            .map(cell_center)
            .filter(|&center| clear(center))
            .min_by(|a, b| a.distance_squared(point).total_cmp(&b.distance_squared(point)))
            .unwrap_or(point)
    }

    pub fn path(&self, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
        let start = cell_of(self.nearest_free(from, &[]))?;
        let goal = cell_of(self.nearest_free(to, &[]))?;
        let mut cost = vec![u32::MAX; self.walkable.len()];
        let mut previous = vec![usize::MAX; self.walkable.len()];
        let mut open = BinaryHeap::new();
        cost[start] = 0;
        open.push((Reverse(estimate(start, goal)), start));
        while let Some((_, cell)) = open.pop() {
            if cell == goal {
                break;
            }
            let (column, row) = ((cell % COLUMNS) as i32, (cell / COLUMNS) as i32);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let Some(next) = self.open_cell(column + dx, row + dz) else {
                    continue;
                };
                let diagonal = dx != 0 && dz != 0;
                if diagonal && (self.open_cell(column + dx, row).is_none() || self.open_cell(column, row + dz).is_none()) {
                    continue;
                }
                let next_cost = cost[cell] + if diagonal { 14 } else { 10 };
                if next_cost < cost[next] {
                    cost[next] = next_cost;
                    previous[next] = cell;
                    open.push((Reverse(next_cost + estimate(next, goal)), next));
                }
            }
        }
        if cost[goal] == u32::MAX {
            return None;
        }
        let mut cells = vec![goal];
        while let Some(&last) = cells.last() {
            if last == start {
                break;
            }
            cells.push(previous[last]);
        }
        cells.reverse();
        let mut points: Vec<Vec2> = cells.into_iter().map(cell_center).collect();
        points[0] = from;
        if self.is_walkable(to) {
            let last = points.len() - 1;
            if last == 0 {
                points.push(to);
            } else {
                points[last] = to;
            }
        }
        Some(self.straighten(points))
    }

    fn open_cell(&self, column: i32, row: i32) -> Option<usize> {
        if column < 0 || row < 0 || column >= COLUMNS as i32 || row >= ROWS as i32 {
            return None;
        }
        let cell = row as usize * COLUMNS + column as usize;
        self.walkable[cell].then_some(cell)
    }

    fn straighten(&self, points: Vec<Vec2>) -> Vec<Vec2> {
        let mut result = Vec::new();
        let mut anchor = 0;
        while anchor + 1 < points.len() {
            let mut reach = anchor + 1;
            while reach + 1 < points.len() && self.clear_line(points[anchor], points[reach + 1]) {
                reach += 1;
            }
            result.push(points[reach]);
            anchor = reach;
        }
        result
    }

    fn clear_line(&self, from: Vec2, to: Vec2) -> bool {
        let steps = (from.distance(to) / (CELL * 0.4)).ceil().max(1.0) as usize;
        (0..=steps).all(|step| self.is_walkable(from.lerp(to, step as f32 / steps as f32)))
    }
}

fn cell_of(point: Vec2) -> Option<usize> {
    if point.x < 0.0 || point.y < 0.0 || point.x >= WIDTH || point.y >= DEPTH {
        return None;
    }
    let column = ((point.x / CELL) as usize).min(COLUMNS - 1);
    let row = ((point.y / CELL) as usize).min(ROWS - 1);
    Some(row * COLUMNS + column)
}

fn cell_center(cell: usize) -> Vec2 {
    Vec2::new((cell % COLUMNS) as f32 + 0.5, (cell / COLUMNS) as f32 + 0.5) * CELL
}

fn estimate(from: usize, to: usize) -> u32 {
    let dx = (from % COLUMNS).abs_diff(to % COLUMNS) as u32;
    let dz = (from / COLUMNS).abs_diff(to / COLUMNS) as u32;
    10 * dx.max(dz) + 4 * dx.min(dz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cast::Cast;

    #[test]
    fn built_in_cast_matches_layout() {
        let layout = Layout::new();
        let cast = Cast::built_in();
        assert_eq!(cast.validate(&layout), Ok(()));
        assert_eq!(cast.characters.len(), 27);
        assert!(cast.characters.iter().all(|c| c.actions.len() == 4 && c.idle.len() >= 6));
    }

    #[test]
    fn every_place_is_reachable_from_every_desk() {
        let layout = Layout::new();
        for (index, desk) in layout.desks.iter().enumerate() {
            assert!(layout.is_walkable(desk.seat()), "desk {index} seat {:?} is blocked", desk.seat());
            for place in layout.places.iter().filter(|place| site_of(place.pos) == site_of(desk.seat())) {
                assert!(layout.is_walkable(place.pos), "{} {:?} is blocked", place.id, place.pos);
                let path = layout.path(desk.seat(), place.pos);
                assert!(path.is_some(), "desk {index} cannot reach {}", place.id);
                assert!(path.unwrap().last().unwrap().distance(place.pos) < 0.01);
            }
        }
    }

    #[test]
    fn sites_are_not_connected() {
        let layout = Layout::new();
        let home = layout.desks[0].seat();
        assert!(layout.path(home, layout.place("warehouse_rack").unwrap().pos).is_none());
        assert!(layout.desks.iter().all(|desk| site_of(desk.seat()).is_some()));
    }

    #[test]
    fn taken_spots_are_avoided() {
        let layout = Layout::new();
        let spot = layout.place("coffee").unwrap().pos;
        assert!(layout.nearest_free(spot, &[spot]).distance(spot) > 0.5);
    }
}
