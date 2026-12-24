//! What stood in shops, offices, cafés, bars and hotels. A shop sold what the sign outside says.
use super::*;
use std::f32::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trade {
    Clothes,
    Food,
    Books,
    Records,
    Radios,
    Gifts,
    Salon,
    Cafe,
    Fast,
    Restaurant,
    /// Many counters round the same tables.
    Hall,
    Pub,
    Dance,
}
use Trade::*;
impl Trade {
    fn of(sign: &str) -> Option<Trade> {
        Some(match sign {
            "FÖT" | "ÚTIVIST" | "SKÓR" | "NOTAÐ OG NÝTT" | "VEFNAÐUR" | "SKÓSMIÐUR" => Clothes,
            "MATVÖRUR" | "FISKUR" | "KJÖT" | "OSTAR" | "SÆLGÆTI" | "SJOPPA" | "VÍNBÚÐ" | "TE" | "APÓTEK" => Food,
            "BÓKABÚÐ" | "BÓKASAFN" | "RITFÖNG" => Books,
            "PLÖTUR" => Records,
            "RAFTÆKI" | "LJÓSMYNDIR" => Radios,
            "HÁRSTOFA" | "SNYRTISTOFA" | "HÚÐFLÚR" => Salon,
            "KAFFI" | "BAKARÍ" => Cafe,
            "SKYNDIBITI" | "PIZZUR" | "HAMBORGARAR" | "PYLSUR" | "ÍS" => Fast,
            "VEITINGAR" => Restaurant,
            "MATHÖLL" => Hall,
            "BAR" | "KRÁ" => Pub,
            "DANS" => Dance,
            "MINJAGRIPIR" | "GALLERÍ" | "SKARTGRIPIR" | "BÚSÁHÖLD" | "BLÓM" | "ILMVÖTN" | "ÚRSMIÐUR" | "GLERAUGU" | "FORNMUNIR" | "HÚSGÖGN" | "SAFN" => Gifts,
            _ => return None,
        })
    }
    fn eats(self) -> bool {
        matches!(self, Cafe | Fast | Restaurant | Hall)
    }
    fn drinks(self) -> bool {
        matches!(self, Pub | Dance)
    }
    /// What there was on the shelves.
    fn stock(self) -> &'static [&'static str] {
        match self {
            Clothes => &["folded_clothes", "folded_clothes", "shoes"],
            Food => &["carton", "flour_bag", "cereal_box", "jar", "wine_bottle", "toilet_roll", "soap_bottle"],
            Books => &["books_row", "books_row", "books_pile", "magazines"],
            Records => &["books_row", "magazines", "old_radio"],
            Radios => &["old_radio", "telephone", "table_lamp"],
            Gifts => &["vase", "teddy", "candle", "mug", "plates", "photo_stand", "blocks"],
            Salon => &["soap_bottle", "towels", "vase"],
            Cafe => &["mug", "plates", "mug", "tumbler", "jar"],
            Fast | Restaurant | Hall => &["plates", "tumbler", "jar", "wine_bottle", "flour_bag"],
            Pub | Dance => &["wine_bottle", "wine_bottle", "tumbler", "carton"],
        }
    }
}

/// What a storey was used for, as `loot_item` calls it. Over a shop there are homes or offices, or a hotel if a sign says so.
pub(super) fn usage(plan: &Plan, s: i32) -> &'static str {
    match &*plan.b.usage {
        "office" => "office",
        "hotel" => "hotel",
        "shop" if s == 0 => "shop",
        "food" if s == 0 => "food",
        "bar" if s == 0 => "bar",
        "shop" | "food" | "bar" if plan.b.signs.iter().any(|s| matches!(&*s.0, "HÓTEL" | "GISTING")) => "hotel",
        "shop" | "food" | "bar" if plan.b.area > 500.0 || Rng::new(plan.seed * 1039).chance(0.4) => "office",
        _ => "home",
    }
}
/// Give the rooms of a storey, largest first, something to be. `cells` is how big each is.
pub(super) fn deal(plan: &Plan, s: i32, r: &mut Rng, mut left: Vec<usize>, cells: impl Fn(usize) -> i32, entry: &HashSet<usize>, hall: impl Fn(usize) -> bool) -> Vec<(usize, Room)> {
    let mut all = vec![];
    let used = usage(plan, s);
    let mut trades: Vec<Trade> = plan.b.signs.iter().filter_map(|s| Trade::of(&s.0)).collect();
    trades.dedup();
    if matches!(used, "shop" | "food" | "bar") {
        if trades.is_empty() {
            trades.push(match used {
                "food" => Restaurant,
                "bar" => Pub,
                _ => *r.pick(&[Clothes, Food, Books, Radios, Gifts]),
            });
        }
        // The other signs are of the counters in it.
        if trades.contains(&Hall) {
            trades = vec![Hall];
        }
        // What the place is known for gets the largest room.
        trades.sort_by_key(|t| match used {
            "food" => !(t.eats() || *t == Food),
            "bar" => !t.drinks(),
            _ => false,
        });
        let many = trades.len() > 1;
        let mut next = trades.into_iter().cycle();
        let first = next.next().unwrap();
        all.push((left.remove(0), Room::Shop(first)));
        // Not where one comes in from the street.
        if left.len() > 1 && let Some(n) = left.iter().rposition(|k| !entry.contains(k)) {
            all.push((left.remove(n), Room::Toilet));
        }
        for (n, k) in left.into_iter().enumerate() {
            let what = match () {
                _ if first.eats() && !entry.contains(&k) && n == many as usize => Room::Galley,
                _ if cells(k) >= 9 && (entry.contains(&k) || n == 0 || first == Hall) => Room::Shop(next.next().unwrap()),
                _ if hall(k) => Room::Passage,
                _ if n == 1 => *r.pick(&[Room::Office, Room::Kitchen]),
                _ => Room::Stock,
            };
            all.push((k, what));
        }
        return all;
    }
    if used == "hotel" {
        if left.len() > 1 {
            left.retain(|k| {
                if hall(*k) {
                    all.push((*k, Room::Passage));
                }
                !hall(*k)
            });
        }
        if s == 0 && !left.is_empty() {
            let n = left.iter().position(|k| entry.contains(k) && cells(*k) > 4).unwrap_or(0);
            all.push((left.remove(n), Room::Lobby));
            trades.retain(|t| t.eats() || t.drinks());
            if trades.is_empty() {
                trades.push(Restaurant);
            }
            for (n, t) in trades.into_iter().enumerate() {
                if left.len() > 1 + n * 3 {
                    all.push((left.remove(0), Room::Shop(t)));
                }
            }
            for (least, what) in [(2, Room::Galley), (3, Room::Toilet), (4, Room::Office)] {
                if left.len() >= least {
                    all.push((left.pop().unwrap(), what));
                }
            }
        }
        // The small rooms are baths.
        for _ in 0..left.len() / 3 {
            all.push((left.pop().unwrap(), Room::Bath));
        }
        all.extend(left.into_iter().map(|k| (k, Room::Guest)));
        return all;
    }
    if left.len() > 1 {
        left.retain(|k| {
            if hall(*k) {
                all.push((*k, Room::Passage));
            }
            !hall(*k)
        });
    }
    if s == 0 && let Some(n) = left.iter().position(|k| entry.contains(k) && cells(*k) > 4) && left.len() > 1 {
        all.push((left.remove(n), Room::Lobby));
    }
    let n = left.len();
    for (least, what) in [(3, Room::Toilet), (5, Room::Archive), (12, Room::Toilet)] {
        if n >= least && let Some(k) = left.iter().rposition(|k| !entry.contains(k)) {
            all.push((left.remove(k), what));
        }
    }
    for (least, what) in [(4, Room::Meeting), (5, Room::Kitchen)] {
        if n >= least {
            all.push((left.remove(1), what));
        }
    }
    all.extend(left.into_iter().map(|k| (k, Room::Office)));
    all
}

/// Part of the length of a top, from -1 to 1.
fn part(p: &Put, from: f32, to: f32) -> Put {
    let m = (from + to) / 2.0 * p.spot.half.x;
    let spot = Spot { c: p.spot.c + p.spot.d * m, half: Vec2::new((to - from) / 2.0 * p.spot.half.x, p.spot.half.y), ..p.spot };
    Put { spot, pos: p.pos + Quat::from_rotation_y(p.yaw) * Vec3::X * m, ..*p }
}

impl Home<'_> {
    pub(super) fn work(&mut self, out: &mut Built, room: usize, s: i32, kind: Room, area: f32) {
        match kind {
            Room::Shop(trade) => self.shop(out, room, s, trade, area),
            Room::Office => self.office(out, room, s, area),
            Room::Guest => (0..(area / 24.0).clamp(1.0, 12.0) as i32).for_each(|_| self.guest(out, room, s, area)),
            Room::Galley => self.galley(out, room, s, area),
            Room::Lobby if self.usage[s as usize] == "hotel" => self.reception(out, room, s, area),
            Room::Passage if self.usage[s as usize] == "hotel" => {
                for _ in 0..1 + (area / 8.0).min(6.0) as i32 {
                    self.hang(room, "painting", [0.43, 0.32, 0.03], 1.6);
                    let name = *self.r.pick(&["towels", "suitcase", "laundry", "shoes"]);
                    self.strew(s, room, name);
                }
                self.along(out, room, "house_plant");
                if self.r.chance(0.3) {
                    self.along(out, room, "luggage_cart");
                }
            }
            Room::Lobby => {
                if let Some((p, ..)) = self.till(out, room, "shop_counter", &[1.0, 0.0]) {
                    self.lay(out, &part(&p, -1.0, 0.3), &["telephone", "paper_tray", "vase"], true);
                }
                if let Some(p) = self.along(out, room, "sofa") {
                    let n = p.spot.d.perp();
                    if let Some(t) = self.stand(out, s, room, "table", p.spot.c + n * 0.95, n) {
                        self.lay(out, &t, &["magazines", "magazines", "mug"], false);
                    }
                    self.over(&p, "painting", [0.43, 0.32, 0.03], 1.6);
                }
                for name in ["house_plant", "water_cooler", "armchair", "house_plant", "wastebasket"] {
                    self.along(out, room, name);
                }
                self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.9);
                self.hang(room, "notice_board", [0.51, 0.37, 0.03], 1.5);
            }
            Room::Meeting => {
                let (y, x) = (0.58, 0.76);
                let round: Vec<(&'static str, Vec2, f32)> = [("meeting_table", Vec2::ZERO, 0.0)].into_iter().chain([-x, 0.05, x].into_iter().flat_map(|x| [("swivel_chair", Vec2::new(x, y), PI), ("swivel_chair", Vec2::new(x, -y), 0.0)])).collect();
                let table = [&round[..], &round[..3], &round[..1]].into_iter().find_map(|set| self.middle(out, room, s, set)).map(|p| p[0]);
                if let Some(p) = table.or_else(|| self.along(out, room, "meeting_table")) {
                    self.lay(out, &p, &["papers", "mug", "tumbler", "paper_tray", "mug", "papers"], true);
                }
                self.hang(room, "whiteboard", [0.81, 0.51, 0.09], 1.5);
                if let Some(p) = self.along(out, room, "sideboard") {
                    self.lay(out, &p, &["coffee_machine", "mug", "tumbler", "telephone"], true);
                }
                self.along(out, room, "house_plant");
                self.strew(s, room, "papers");
            }
            Room::Archive => {
                for _ in 0..2 + (area / 5.0) as i32 {
                    self.along(out, room, "filing_cabinet");
                }
                for _ in 0..1 + (area / 6.0) as i32 {
                    self.shelved(out, room, &["binders_row", "binders_row", "books_pile", "paper_tray"]);
                }
                self.along(out, room, "cardboard_box");
                self.along(out, room, "copier");
                for _ in 0..(area / 2.0).min(9.0) as i32 {
                    self.strew(s, room, "papers");
                }
            }
            Room::Toilet => {
                for _ in 0..1 + (area > 7.0) as i32 {
                    self.along(out, room, "toilet").map(|p| self.beside(&p, "toilet_roll"));
                    if let Some(p) = self.along(out, room, "basin") {
                        self.row(out, &p, 0.872, &["soap_bottle"], false, 0.8);
                        self.over(&p, "mirror", [0.25, 0.29, 0.11], 1.5);
                    }
                }
                self.along(out, room, "wastebasket");
                self.along(out, room, "broom");
                self.strew(s, room, "toilet_roll");
            }
            Room::Passage => {
                for name in ["water_cooler", "filing_cabinet", "house_plant", "copier"] {
                    if self.r.chance(0.6) {
                        self.along(out, room, name);
                    }
                }
                self.hang(room, "notice_board", [0.51, 0.37, 0.03], 1.5);
                for _ in 0..1 + (area / 9.0).min(6.0) as i32 {
                    self.hang(room, "painting", [0.43, 0.32, 0.03], 1.6);
                }
                for _ in 0..(area / 4.0).min(12.0) as i32 {
                    self.strew(s, room, "papers");
                }
            }
            _ => {
                // The stockroom.
                let stock = self.uses.iter().find_map(|u| if let Room::Shop(t) = u.1 { Some(t.stock()) } else { None }).unwrap_or(&["jar"]);
                for _ in 0..1 + (area / 6.0).min(6.0) as i32 {
                    self.shelved(out, room, stock);
                }
                if self.uses.iter().any(|u| matches!(u.1, Room::Shop(t) if t.drinks())) {
                    for _ in 0..4 {
                        self.along(out, room, "keg");
                    }
                }
                for name in ["cardboard_box", "plastic_crate", "cardboard_box", "filing_cabinet", "cardboard_box", "broom", "bin"] {
                    if self.r.chance(0.8) {
                        self.along(out, room, name);
                    }
                }
            }
        }
    }

    fn office(&mut self, out: &mut Built, room: usize, s: i32, area: f32) {
        // Desks back to back with a screen between them, where there is room for that.
        let (d, c) = (0.51, 1.01);
        let four = [("desk", Vec2::new(0.0, d), 0.0), ("desk", Vec2::new(0.0, -d), PI), ("partition", Vec2::ZERO, 0.0), ("swivel_chair", Vec2::new(0.08, c), PI), ("swivel_chair", Vec2::new(-0.12, -c), 0.0)];
        let mut desks = vec![];
        if area > 20.0 {
            for _ in 0..(area / 14.0).min(14.0) as i32 {
                let Some(p) = self.middle(out, room, s, &four) else { break };
                desks.extend_from_slice(&p[..2]);
            }
        }
        if desks.is_empty() {
            for _ in 0..1 + (area / 11.0) as i32 {
                if let Some(p) = self.along(out, room, "desk") {
                    self.seat(out, &p, "swivel_chair");
                    desks.push(p);
                }
            }
        }
        for (n, p) in desks.iter().enumerate() {
            // The middle is for the computer.
            let two = [*self.r.pick(&["paper_tray", "binders_row", "books_pile"]), *self.r.pick(&["telephone", "photo_stand", "mug", "table_lamp", "typewriter"])];
            self.lay(out, &part(p, -1.0, -0.35), &two[..1], n % 2 == 0);
            self.lay(out, &part(p, 0.35, 1.0), &two[1..], false);
            if self.r.chance(0.6) {
                self.beside(p, "wastebasket");
            }
        }
        for _ in 0..1 + (area / 16.0).min(6.0) as i32 {
            if let Some(p) = self.along(out, room, "filing_cabinet") {
                let on = *self.r.pick(&["pot_plant", "binders_row", "books_pile"]);
                self.lay(out, &p, &[on], false);
            }
        }
        for _ in 0..1 + (area / 30.0).min(4.0) as i32 {
            self.shelved(out, room, &["binders_row", "binders_row", "books_row", "paper_tray", "pot_plant"]);
        }
        self.along(out, room, "house_plant");
        self.hang(room, "coat_rack", [0.5, 0.65, 0.17], 1.6);
        if area > 20.0 {
            self.along(out, room, "copier");
            self.along(out, room, "water_cooler");
        }
        let one = *self.r.pick(&[("whiteboard", [0.81, 0.51, 0.09]), ("notice_board", [0.51, 0.37, 0.03]), ("painting", [0.43, 0.32, 0.03])]);
        self.hang(room, one.0, one.1, 1.5);
        self.hang(room, "calendar", [0.16, 0.22, 0.02], 1.5);
        self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.9);
        for _ in 0..1 + (area / 5.0).min(14.0) as i32 {
            self.strew(s, room, "papers");
        }
    }

    /// A counter not far from the way in, with room for someone behind it.
    /// Also which wall it is by, how far along that, and how far from it.
    fn till(&mut self, out: &mut Built, room: usize, name: &'static str, slack: &[f32]) -> Option<(Put, usize, f32, f32)> {
        let door = self.ways[room].first().map_or(Vec2::ZERO, |k| self.at(*k));
        let mut all: Vec<(f32, usize, f32)> = vec![];
        for (k, r) in self.walls[room].iter().map(|k| (*k, &self.runs[*k])) {
            let mut t = 0.86;
            while t < r.len - 0.86 {
                all.push(((r.o + r.d * t + r.n * 1.3).distance(door), k, t));
                t += 0.4;
            }
        }
        all.retain(|a| a.0 > 2.0);
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        slack.iter().find_map(|slack| all.iter().take(60).find_map(|(_, k, t)| self.place(out, *k, name, *t, *slack).map(|p| (p, *k, *t, *slack))))
    }
    /// A long one, of up to so many pieces, with something against the wall behind each.
    fn bar(&mut self, out: &mut Built, room: usize, name: &'static str, back: Option<&'static str>, most: usize) -> Vec<(Put, usize, f32)> {
        let Some((p, k, t, slack)) = self.till(out, room, name, &[1.3, 1.0, 0.0]) else { return vec![] };
        let mut all = vec![(p, k, t)];
        for side in [1.0, -1.0] {
            let mut t = t;
            while all.len() < most {
                t += side * (ware(name).1 * 2.0 + 0.01);
                let Some(p) = self.place(out, k, name, t, slack) else { break };
                all.push((p, k, t));
            }
        }
        for (p, k, t) in all.iter().filter(|_| slack > 0.0) {
            if let Some(back) = back {
                self.place(out, *k, back, *t, 0.0);
            }
            // Nothing else goes where the staff stood.
            let behind = Spot { c: p.spot.c - p.spot.d.perp() * (p.spot.half.y + slack / 2.0), half: Vec2::new(p.spot.half.x, slack / 2.0 - 0.01), y: [0.0, 1.0], ..p.spot };
            self.storeys[p.s as usize].taken.push(behind);
        }
        all
    }
    fn stools(&mut self, out: &mut Built, p: &Put) {
        let n = p.spot.d.perp();
        for x in [-0.62, 0.62] {
            self.stand(out, p.s, p.room, "bar_stool", p.spot.c + p.spot.d * x + n * 0.56, n);
        }
    }
    /// What the money went into, at one end of a counter. It faces whoever stood behind it.
    fn money(&mut self, p: &Put, computer: f32) {
        let q = part(p, 0.35, 0.95);
        if self.r.chance(computer) {
            self.desks.push((&TILL, q.pos + Vec3::Y * (p.top - TILL.surface), p.yaw + PI));
        } else if self.r.chance(0.7) {
            self.thing(p.room, "cash_register", q.pos + Vec3::Y * p.top, Quat::from_rotation_y(p.yaw + PI), Vec3::ONE);
        } else {
            self.drop(p.s, p.room, "cash_register", p.spot.c + p.spot.d.perp() * 0.75, false);
        }
    }
    /// Benches along the walls, with a table each and chairs across from them.
    fn booths(&mut self, out: &mut Built, room: usize, s: i32, most: i32) {
        let set = [("booth", Vec2::ZERO, 0.0), ("dining_table", Vec2::new(0.0, 0.73), 0.0), ("chair", Vec2::new(-0.33, 1.18), PI), ("chair", Vec2::new(0.35, 1.22), PI)];
        let mut left = most;
        for k in self.walls[room].clone() {
            let mut t = 0.75;
            while t < self.runs[k].len - 0.72 && left > 0 {
                let r = &self.runs[k];
                let (c, d) = (r.o + r.d * t + r.n * 0.32, -r.n.perp());
                let low = r.wins.iter().any(|w| w[0] < t + 0.7 && w[1] > t - 0.7 && w[2] < 0.8);
                match if low { None } else { self.group(out, s, room, &set, c, d) } {
                    Some(p) => {
                        self.lay(out, &p[1], &["plate", "tumbler", "candle", "mug"], left % 3 == 0);
                        left -= 1;
                        t += 1.45;
                    }
                    None => t += 0.3,
                }
            }
        }
    }
    /// Small round tables for two.
    fn tables(&mut self, out: &mut Built, room: usize, s: i32, most: i32, on: &[&'static str]) {
        let set = [("cafe_table", Vec2::ZERO, 0.0), ("chair", Vec2::new(0.03, 0.44), PI), ("chair", Vec2::new(-0.04, -0.46), 0.0)];
        for _ in 0..most {
            let Some(p) = self.middle(out, room, s, &set) else { break };
            self.lay(out, &p[0], on, false);
        }
    }

    fn galley(&mut self, out: &mut Built, room: usize, s: i32, area: f32) {
        for name in ["stove", "sink_unit", "fridge", "stove"] {
            self.along(out, room, name);
        }
        for n in 0..1 + (area / 8.0).min(5.0) as i32 {
            let p = if n == 0 { self.middle(out, room, s, &[("steel_table", Vec2::ZERO, 0.0)]).map(|p| p[0]) } else { None };
            if let Some(p) = p.or_else(|| self.along(out, room, "steel_table")) {
                let two = [*self.r.pick(&["pan", "knife_block", "bowl"]), *self.r.pick(&["plates", "jar", "flour_bag"])];
                self.lay(out, &p, &two, n == 0);
            }
        }
        for _ in 0..1 + (area / 14.0).min(3.0) as i32 {
            self.shelved(out, room, &["plates", "plates", "jar", "bowl", "flour_bag"]);
        }
        self.along(out, room, "bin");
        self.along(out, room, "plastic_crate");
        self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.9);
        for name in ["broken_plate", "pan", "broken_plate"] {
            self.strew(s, room, name);
        }
    }
    fn reception(&mut self, out: &mut Built, room: usize, s: i32, area: f32) {
        let desk = self.bar(out, room, "shop_counter", None, if area > 25.0 { 2 } else { 1 });
        if let Some((p, k, t)) = desk.first() {
            self.money(p, 1.0);
            self.lay(out, &part(p, -1.0, 0.3), &["telephone", "papers"], true);
            self.pin(*k, "key_rack", *t, [0.61, 0.39, 0.11], 1.6);
        }
        if let Some((p, ..)) = desk.get(1) {
            self.lay(out, p, &["vase", "paper_tray", "magazines"], false);
        }
        for _ in 0..1 + (area / 30.0).min(3.0) as i32 {
            if let Some(p) = self.along(out, room, "sofa") {
                let n = p.spot.d.perp();
                self.spread(s, room, "rug", Vec2::new(1.0, 0.7), p.spot.c + n * 0.95, p.spot.d);
                if let Some(t) = self.stand(out, s, room, "table", p.spot.c + n * 0.95, n) {
                    self.lay(out, &t, &["magazines", "mug", "magazines"], false);
                }
                self.over(&p, "painting", [0.43, 0.32, 0.03], 1.6);
            }
            for name in ["armchair", "house_plant", "floor_lamp"] {
                self.along(out, room, name);
            }
        }
        for name in ["luggage_cart", "suitcase", "suitcase"] {
            self.along(out, room, name);
        }
        self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.9);
        self.hang(room, "painting", [0.43, 0.32, 0.03], 1.6);
    }
    /// Every one of them the same.
    fn guest(&mut self, out: &mut Built, room: usize, s: i32, area: f32) {
        let bed = if area > 9.0 { self.along(out, room, "double_bed") } else { None }.or_else(|| self.along(out, room, "bed"));
        if let Some(p) = bed {
            for (side, on) in [(-1.0, ["table_lamp", "telephone"]), (1.0, ["table_lamp", "open_book"])] {
                let c = p.spot.c + p.spot.d * side * (p.spot.half.x + 0.27) - p.spot.d.perp() * (p.spot.half.y - 0.21);
                if let Some(t) = self.stand(out, s, room, "nightstand", c, p.spot.d.perp()) {
                    self.lay(out, &t, &on, false);
                }
            }
            self.over(&p, "painting", [0.43, 0.32, 0.03], 1.65);
        }
        if let Some(p) = self.along(out, room, "sideboard") {
            let q = part(&p, -0.7, -0.1);
            self.thing(room, "television", q.pos + Vec3::Y * p.top, Quat::from_rotation_y(p.yaw), Vec3::ONE);
            self.lay(out, &part(&p, 0.1, 1.0), &["kettle", "mug"], true);
        }
        for name in ["wardrobe", "armchair", "suitcase", "wastebasket"] {
            self.along(out, room, name);
        }
        self.hang(room, "mirror", [0.25, 0.29, 0.11], 1.5);
        let name = *self.r.pick(&["towels", "laundry", "shoes"]);
        self.strew(s, room, name);
    }
    /// Rows down the length of the room, two and two back to back if they are to be seen from one side only.
    fn aisles(&mut self, out: &mut Built, room: usize, s: i32, name: &'static str, double: bool, most: usize) -> Vec<Put> {
        let w = ware(name);
        let (lo, hi) = self.nodes[room].iter().map(|k| self.at(*k)).fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let size = hi - lo;
        let (d, long, wide) = if size.x > size.y { (Vec2::X, size.x, size.y) } else { (Vec2::Y, size.y, size.x) };
        let deep = if double { w.2 * 2.0 } else { w.2 };
        // As many as go in with a good metre between them.
        let rows = ((wide - 1.0) / (deep * 2.0 + 1.25)).floor().max(1.0);
        let mut all = vec![];
        for row in 0..rows as i32 {
            let y = wide * (row as f32 + 0.5) / rows;
            let mut x = 1.3 + w.1;
            let mut n = 0;
            while x + w.1 + 1.0 < long && all.len() < most {
                let c = lo + d * x + d.perp().abs() * y;
                let far = |c: Vec2| { let p = (c / STEP).round().as_ivec2(); self.node(p.x, p.y).is_some_and(|k| self.storeys[s as usize].wall[k] > 0.95) };
                let sides: &[f32] = if double { &[1.0, -1.0] } else { &[1.0] };
                let spots: Vec<(Spot, Vec2)> = sides.iter().map(|k| { let n = d.perp() * *k; (Spot { c: c + if double { n * (w.2 + 0.005) } else { Vec2::ZERO }, half: Vec2::new(w.1, w.2), d: -n.perp(), y: [0.0, w.3] }, n) }).collect();
                let only: Vec<Spot> = spots.iter().map(|p| p.0).collect();
                if far(c - d * w.1) && far(c + d * w.1) && self.r.chance(0.94) && only.iter().all(|c| self.free(s, room, *c)) && self.settle(s, room, &only, None) {
                    all.extend(spots.into_iter().map(|(c, n)| self.set(out, s, room, name, c, n)));
                }
                n += 1;
                // A way across after every third.
                x += w.1 * 2.0 + if n % 3 == 0 { 1.3 } else { 0.01 };
            }
        }
        all
    }
    /// Shelves with the same thing side by side, as far as nobody has been there.
    fn filled(&mut self, out: &mut Built, p: &Put, stock: &[&'static str]) {
        for i in 0..4 {
            let what = *self.r.pick(stock);
            self.row(out, p, 0.142 + i as f32 * 0.36, &[what; 4], i == 2, 0.32);
        }
    }

    /// Somewhere to eat or drink.
    fn serve(&mut self, out: &mut Built, room: usize, s: i32, trade: Trade, area: f32) {
        let some = |per: f32, most: f32| 1 + (area / per).min(most) as i32;
        let board = [0.6, 0.4, 0.03];
        let (name, back, most) = match trade {
            Pub | Dance => ("bar_counter", Some("back_bar"), if area > 28.0 { 3 } else { 2 }),
            Restaurant => ("bar_counter", Some("back_bar"), 1),
            Fast if area > 20.0 => ("shop_counter", None, 2),
            _ => ("shop_counter", None, 1),
        };
        for _ in 0..if trade == Hall { some(30.0, 5.0) } else { 1 } {
            for (n, (p, k, t)) in self.bar(out, room, name, back, most).into_iter().enumerate() {
                if n == 0 {
                    self.money(&p, 0.3);
                }
                let left = part(&p, -1.0, if n == 0 { 0.3 } else { 1.0 });
                match trade {
                    Pub | Dance | Restaurant => {
                        let taps = part(&p, -0.75, -0.15);
                        if n < 2 {
                            self.thing(room, "beer_taps", taps.pos + Vec3::Y * p.top, Quat::from_rotation_y(p.yaw), Vec3::ONE);
                        }
                        self.lay(out, &part(&p, -0.1, if n == 0 { 0.3 } else { 1.0 }), if n == 0 { &["tumbler"] } else { &["tumbler", "wine_bottle", "mug"] }, n == 1);
                    }
                    Cafe => self.lay(out, &left, &["coffee_machine", "mug", "plates"], true),
                    _ => self.lay(out, &left, &["paper_tray", "tumbler", "plates"], true),
                }
                if trade != Fast && trade != Hall {
                    self.stools(out, &p);
                }
                if back.is_none() {
                    self.pin(k, "menu_board", t, board, 1.95);
                }
                if trade == Cafe {
                    // Next to it, at the same distance from the wall.
                    let c = p.spot.c + p.spot.d * (p.spot.half.x + 0.61);
                    let n = p.spot.d.perp();
                    if self.stand(out, s, room, "pastry_case", c, n).is_none() {
                        self.stand(out, s, room, "pastry_case", p.spot.c * 2.0 - c, n);
                    }
                }
            }
        }
        match trade {
            Cafe => {
                if let Some(p) = self.along(out, room, "sofa") {
                    self.over(&p, "painting", [0.43, 0.32, 0.03], 1.6);
                }
                self.along(out, room, "drinks_cooler");
                self.along(out, room, "bookshelf");
                self.tables(out, room, s, some(6.0, 11.0), &["mug", "plate", "magazines"]);
            }
            Fast => {
                self.along(out, room, "drinks_cooler");
                self.booths(out, room, s, some(12.0, 6.0));
                self.tables(out, room, s, some(12.0, 6.0), &["tumbler", "plate"]);
            }
            Restaurant => {
                self.booths(out, room, s, some(22.0, 4.0));
                for _ in 0..some(9.0, 11.0) {
                    self.dine(out, room, s);
                }
                if let Some(p) = self.along(out, room, "sideboard") {
                    self.lay(out, &p, &["plates", "candle", "plates", "tumbler"], false);
                }
                self.hang(room, "menu_board", board, 1.6);
            }
            Hall => {
                for _ in 0..some(8.0, 15.0) {
                    self.dine(out, room, s);
                }
                self.along(out, room, "drinks_cooler");
                self.along(out, room, "bin");
            }
            Pub => {
                self.along(out, room, "jukebox");
                self.hang(room, "dartboard", [0.23, 0.23, 0.05], 1.73);
                self.booths(out, room, s, some(14.0, 6.0));
                self.tables(out, room, s, some(9.0, 8.0), &["tumbler", "tumbler", "wine_bottle"]);
                self.along(out, room, "keg");
                self.along(out, room, "keg");
                self.hang(room, "menu_board", board, 1.6);
            }
            _ => {
                // The floor is left for dancing.
                for _ in 0..4 {
                    self.along(out, room, "speaker");
                }
                self.booths(out, room, s, some(25.0, 4.0));
                let nodes = &self.nodes[room];
                let mid = nodes.iter().map(|k| self.at(*k)).sum::<Vec2>() / nodes.len().max(1) as f32;
                if let Some(k) = nodes.iter().copied().min_by(|a, b| self.at(*a).distance_squared(mid).total_cmp(&self.at(*b).distance_squared(mid))) {
                    self.pend(s, room, "disco_ball", self.world(self.at(k)));
                }
            }
        }
        for _ in 0..some(20.0, 5.0) {
            self.hang(room, "painting", [0.43, 0.32, 0.03], 1.6);
        }
        if trade.eats() {
            self.along(out, room, "house_plant");
            self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.9);
        }
        for _ in 0..some(9.0, 9.0) {
            let name = *self.r.pick(if trade.drinks() { &["wine_bottle", "tumbler", "wine_bottle"] } else { &["broken_plate", "tumbler", "papers"] });
            self.strew(s, room, name);
        }
    }

    fn shop(&mut self, out: &mut Built, room: usize, s: i32, trade: Trade, area: f32) {
        if trade.eats() || trade.drinks() {
            return self.serve(out, room, s, trade, area);
        }
        if let Some((p, ..)) = self.till(out, room, "shop_counter", &[1.0, 0.0]) {
            self.money(&p, 0.0);
            self.lay(out, &part(&p, -1.0, 0.3), &["magazines", "mug", "telephone"], true);
        }
        // In the windows.
        let wins: Vec<(Vec2, Vec2)> = self.walls[room].iter().map(|k| &self.runs[*k]).flat_map(|r| r.wins.iter().filter(|w| w[2] < 0.6 && w[1] - w[0] > 1.0).map(|w| (r.o + r.d * (w[0] + w[1]) / 2.0, r.n))).collect();
        for (c, n) in wins.into_iter().take(6) {
            match trade {
                Clothes => { self.stand(out, s, room, "mannequin", c + n * 0.5, -n); }
                Gifts => { self.stand(out, s, room, "display_case", c + n * 0.45, n); }
                _ => {}
            }
        }
        let some = |per: f32, most: f32| 1 + (area / per).min(most) as i32;
        match trade {
            Clothes => {
                self.aisles(out, room, s, "clothes_rail", false, 14);
                for _ in 0..some(14.0, 6.0) {
                    if let Some(p) = self.along(out, room, "gondola") {
                        self.filled(out, &p, trade.stock());
                    }
                }
                self.hang(room, "mirror", [0.25, 0.29, 0.11], 1.5);
                self.along(out, room, "mannequin");
                for _ in 0..some(12.0, 6.0) {
                    let name = *self.r.pick(&["laundry", "shoes", "folded_clothes"]);
                    self.strew(s, room, name);
                }
            }
            Salon => {
                // Chairs in front of mirrors.
                let mut left = some(8.0, 5.0);
                for k in self.walls[room].clone() {
                    let mut t = 0.7;
                    while t < self.runs[k].len - 0.5 && left > 0 {
                        let (c, n) = (self.runs[k].o + self.runs[k].d * t, self.runs[k].n);
                        let mirror = [0.25, 0.29, 0.11];
                        if self.stand(out, s, room, "salon_chair", c + n * 0.95, -n).is_some() {
                            self.pin(k, "mirror", t, mirror, 1.45);
                            left -= 1;
                        }
                        t += 1.6;
                    }
                }
                self.along(out, room, "basin");
                if let Some(p) = self.along(out, room, "drawers") {
                    self.lay(out, &p, trade.stock(), true);
                }
                if let Some(p) = self.along(out, room, "sofa") {
                    self.over(&p, "painting", [0.43, 0.32, 0.03], 1.6);
                }
                self.strew(s, room, "magazines");
                self.strew(s, room, "towels");
            }
            _ => {
                let (name, double) = if trade == Records { ("record_bin", false) } else { ("gondola", true) };
                for p in self.aisles(out, room, s, name, double, 28) {
                    if name == "gondola" {
                        self.filled(out, &p, trade.stock());
                    }
                }
                let wall = match trade {
                    Books | Records => "bookshelf",
                    Gifts => "display_case",
                    Radios => "sideboard",
                    _ => "drinks_cooler",
                };
                for _ in 0..some(18.0, 6.0) {
                    if let Some(p) = self.along(out, room, wall) && trade == Radios {
                        for x in [-0.42, 0.42] {
                            let q = part(&p, x - 0.1, x + 0.1);
                            self.thing(room, "television", q.pos + Vec3::Y * 0.565, Quat::from_rotation_y(p.yaw), Vec3::ONE);
                        }
                    }
                    if let Some(p) = self.along(out, room, "gondola") {
                        self.filled(out, &p, trade.stock());
                    }
                }
                if trade == Food {
                    self.along(out, room, "shopping_trolley");
                    self.strew(s, room, "shopping_basket");
                    self.strew(s, room, "shopping_basket");
                }
                for _ in 0..some(9.0, 9.0) {
                    let name = *self.r.pick(trade.stock());
                    self.strew(s, room, name);
                }
            }
        }
        if trade != Salon {
            for _ in 0..some(40.0, 3.0) {
                self.hang(room, "sale_poster", [0.43, 0.3, 0.02], 1.8);
            }
        }
    }
}
