use glam::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::f32::consts::{FRAC_PI_2, PI};

pub const WIDTH: f32 = 28.0;
pub const DEPTH: f32 = 18.0;
const CELL: f32 = 0.25;
const COLUMNS: usize = (WIDTH / CELL) as usize;
const ROWS: usize = (DEPTH / CELL) as usize;
const BODY: f32 = 0.17;
const SEAT_GAP: f32 = 0.74;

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

fn desk(x: f32, z: f32, yaw: f32, standing: bool) -> Desk {
    Desk { pos: Vec2::new(x, z), yaw, standing }
}

fn place(id: &'static str, label: &'static str, x: f32, z: f32, yaw: f32, seated: bool) -> Place {
    Place { id, label, pos: Vec2::new(x, z), yaw, seated }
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
        // Dunder Mifflin Scranton Branch (Suite 200) — 27 desks matching the cast order.
        let desks = vec![
            // 0: Michael Scott — Regional Manager's Office
            desk(2.8, 2.3, 0.0, false),
            // 1–2: Reception (Pam Beesly, Erin Hannon)
            desk(2.9, 13.5, 0.0, false),
            desk(5.2, 14.5, FRAC_PI_2, false),
            // 3–5: Accounting Nook behind Reception partition (Angela, Oscar, Kevin)
            desk(2.1, 7.6, FRAC_PI_2, false),
            desk(2.95, 7.6, -FRAC_PI_2, false),
            desk(2.5, 9.8, 0.0, false),
            // 6–9: Sales Pod 1 & 2 (Jim & Dwight facing each other; Stanley & Phyllis)
            desk(8.6, 8.2, FRAC_PI_2, false),
            desk(9.45, 8.2, -FRAC_PI_2, false),
            desk(8.6, 10.4, FRAC_PI_2, false),
            desk(9.45, 10.4, -FRAC_PI_2, false),
            // 10–13: Sales Pod 3 (Andy & Karen) + QA/Supplier Relations (Creed & Meredith)
            desk(13.2, 8.2, FRAC_PI_2, false),
            desk(14.05, 8.2, -FRAC_PI_2, false),
            desk(13.2, 10.4, FRAC_PI_2, false),
            desk(14.05, 10.4, -FRAC_PI_2, false),
            // 14–17: Corporate & Visiting Row (Jan, David Wallace, Robert California, Bob Vance)
            desk(8.2, 15.2, 0.0, false),
            desk(10.4, 15.2, 0.0, false),
            desk(12.6, 15.2, 0.0, false),
            desk(14.8, 15.2, 0.0, false),
            // 18–23: The Annex (Kelly, Toby, Ryan, Gabe, Holly, Nellie)
            desk(20.2, 2.2, 0.0, false),
            desk(22.7, 2.2, 0.0, false),
            desk(25.2, 2.2, 0.0, false),
            desk(20.2, 6.6, PI, false),
            desk(22.7, 6.6, PI, false),
            desk(25.2, 6.6, PI, false),
            // 24–26: Guest / Warehouse Bay (Carol, Darryl, Roy)
            desk(19.6, 12.0, 0.0, false),
            desk(22.4, 13.0, 0.0, true),
            desk(25.4, 13.0, 0.0, true),
        ];

        let places = vec![
            place("michael_office", "Michael's office", 3.9, 3.8, PI, false),
            place("dundie_shelf", "Dundie Awards shelf", 1.2, 1.4, -FRAC_PI_2, false),
            place("conference_a", "Conference table, left", 7.1, 2.6, FRAC_PI_2, false),
            place("conference_b", "Conference table, right", 11.2, 2.6, -FRAC_PI_2, false),
            place("whiteboard", "Task whiteboard", 9.1, 1.15, 0.4, false),
            place("coffee", "Coffee maker", 13.5, 1.35, PI, false),
            place("microwave", "Kitchen microwave", 15.6, 1.35, PI, false),
            place("fridge", "Kitchen fridge", 17.3, 1.45, PI, false),
            place("kitchen_table", "Kitchen table", 15.2, 3.9, PI, false),
            place("cooler", "Water cooler", 6.25, 6.2, -FRAC_PI_2, false),
            place("bell", "Manager's door bell", 5.0, 5.7, PI, false),
            place("reception", "Reception desk", 2.9, 14.45, PI, false),
            place("entrance", "Front entrance", 0.95, 15.6, FRAC_PI_2, false),
            place("waiting_sofa", "Waiting area sofa", 2.9, 16.0, 0.0, false),
            place("accounting", "Accounting nook", 2.5, 8.65, 0.0, false),
            place("sales_aisle", "Sales bullpen", 11.2, 9.3, 0.3, false),
            place("jim_dwight", "Between Jim & Dwight", 9.0, 6.6, 0.0, false),
            place("creed_corner", "QA corner", 15.4, 10.6, -FRAC_PI_2, false),
            place("copier", "Copier / printer", 16.6, 13.1, PI, false),
            place("notice", "Safety board", 1.05, 9.0, -FRAC_PI_2, false),
            place("cabinets", "Filing cabinets", 1.12, 6.6, -FRAC_PI_2, false),
            place("window", "Scranton window", 6.5, 1.1, PI, false),
            place("plant", "Office fern", 6.2, 16.4, 0.0, false),
            place("annex", "The Annex", 22.7, 4.4, 0.0, false),
            place("vending", "Vending machines", 26.25, 4.5, FRAC_PI_2, false),
            place("warehouse_pallet", "Paper box pallet", 21.2, 14.8, 0.0, false),
            place("warehouse_rack", "Warehouse shelves", 25.8, 15.2, FRAC_PI_2, false),
            place("pallet_jack", "Pallet jack", 20.6, 15.2, -FRAC_PI_2, false),
        ];

        let blocks = [
            // Outer walls
            block(0.0, DEPTH * 0.5, 0.4, DEPTH),
            block(WIDTH * 0.5, 0.0, WIDTH, 0.4),
            // Michael's office partitions (door gap x: 3.6..5.0)
            block(1.8, 5.0, 3.6, 0.16),
            block(5.4, 5.0, 0.8, 0.16),
            block(5.8, 2.5, 0.16, 5.0),
            // Conference room partitions (door gap x: 10.4..11.7)
            block(8.1, 5.0, 4.6, 0.16),
            block(12.05, 5.0, 0.7, 0.16),
            block(12.4, 2.5, 0.16, 5.0),
            // Annex / Kitchen dividing wall (hallway gap z: 4.1..5.8)
            block(18.4, 2.05, 0.18, 4.1),
            block(18.4, 7.3, 0.18, 3.0),
            // Annex south half-wall (wide opening on right x: 25.0..27.8)
            block(21.7, 8.8, 6.6, 0.18),
            // Low divider between Accounting nook & Reception
            block(2.9, 11.4, 3.4, 0.16),
            // Desk 0: Michael Scott + corner plant & guest chairs
            block(2.8, 2.3, 1.75, 0.8),
            block(0.75, 0.75, 0.65, 0.65),
            block(1.55, 3.65, 0.55, 0.55),
            block(2.65, 3.65, 0.55, 0.55),
            // Desk 1–2: Reception (Pam curved desk, Erin side desk, waiting sofa)
            block(2.9, 13.5, 2.55, 0.8),
            block(5.2, 14.5, 0.8, 1.5),
            block(2.9, 16.9, 2.2, 0.8),
            block(0.75, 17.1, 0.65, 0.65),
            // Filing cabinets & water cooler
            block(0.45, 6.6, 0.55, 1.9),
            block(6.25, 5.45, 0.45, 0.45),
            // Accounting pod (Angela, Oscar) + Kevin
            block(2.525, 7.6, 1.62, 1.52),
            block(2.5, 9.8, 1.52, 0.76),
            // Sales pods (Jim/Dwight + Stanley/Phyllis, Andy/Karen + Creed/Meredith)
            block(9.025, 9.3, 1.62, 3.72),
            block(13.625, 9.3, 1.62, 3.72),
            // Corporate / visitor row
            block(8.2, 15.2, 1.5, 0.76),
            block(10.4, 15.2, 1.5, 0.76),
            block(12.6, 15.2, 1.5, 0.76),
            block(14.8, 15.2, 1.5, 0.76),
            // Conference room table
            block(9.0, 2.6, 3.0, 1.1),
            // Kitchen counter, fridge & small table
            block(14.7, 0.5, 3.9, 0.78),
            block(17.35, 0.55, 0.88, 0.82),
            block(15.2, 3.0, 1.0, 1.0),
            // Copier / printer + fern
            block(16.6, 12.2, 1.05, 0.75),
            block(6.2, 17.15, 0.65, 0.65),
            // Annex desks & vending machines
            block(20.2, 2.2, 1.5, 0.76),
            block(22.7, 2.2, 1.5, 0.76),
            block(25.2, 2.2, 1.5, 0.76),
            block(20.2, 6.6, 1.5, 0.76),
            block(22.7, 6.6, 1.5, 0.76),
            block(25.2, 6.6, 1.5, 0.76),
            block(27.3, 4.45, 0.72, 1.85),
            // Warehouse bay: Carol, Darryl, Roy, racks & pallets
            block(19.6, 12.0, 1.5, 0.76),
            block(22.4, 13.0, 2.1, 0.78),
            block(25.4, 13.0, 2.1, 0.78),
            block(27.1, 15.2, 0.9, 3.0),
            block(21.2, 16.4, 1.3, 1.15),
            block(23.8, 16.4, 1.3, 1.15),
            block(19.4, 15.3, 0.7, 1.0),
        ];

        let mut walkable = vec![true; COLUMNS * ROWS];
        for (index, cell) in walkable.iter_mut().enumerate() {
            let center = cell_center(index);
            let in_bounds = center.x > 0.35 && center.y > 0.35 && center.x < WIDTH - 0.35 && center.y < DEPTH - 0.35;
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
            for place in &layout.places {
                assert!(layout.is_walkable(place.pos), "{} {:?} is blocked", place.id, place.pos);
                let path = layout.path(desk.seat(), place.pos);
                assert!(path.is_some(), "desk {index} cannot reach {}", place.id);
                assert!(path.unwrap().last().unwrap().distance(place.pos) < 0.01);
            }
        }
    }

    #[test]
    fn taken_spots_are_avoided() {
        let layout = Layout::new();
        let spot = layout.place("coffee").unwrap().pos;
        assert!(layout.nearest_free(spot, &[spot]).distance(spot) > 0.5);
    }
}
