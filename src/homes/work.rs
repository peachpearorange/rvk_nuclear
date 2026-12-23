//! What stood in shops and offices. A shop sold what the sign outside says.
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
            "VEITINGAR" | "KAFFI" | "BAR" | "KRÁ" | "SKYNDIBITI" | "PIZZUR" | "HAMBORGARAR" | "PYLSUR" | "BAKARÍ" | "ÍS" | "MATHÖLL" => Cafe,
            "MINJAGRIPIR" | "GALLERÍ" | "SKARTGRIPIR" | "BÚSÁHÖLD" | "BLÓM" | "ILMVÖTN" | "ÚRSMIÐUR" | "GLERAUGU" | "FORNMUNIR" | "HÚSGÖGN" | "SAFN" => Gifts,
            _ => return None,
        })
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
            Cafe => &["mug", "plates", "wine_bottle", "tumbler", "jar"],
        }
    }
}

/// What a storey was used for, as `loot_item` calls it. Over a shop there are homes or offices.
pub(super) fn usage(plan: &Plan, s: i32) -> &'static str {
    match &*plan.b.usage {
        "office" => "office",
        "shop" if s == 0 => "shop",
        "shop" if plan.b.area > 500.0 || Rng::new(plan.seed * 1039).chance(0.4) => "office",
        _ => "home",
    }
}
/// Give the rooms of a storey, largest first, something to be. `cells` is how big each is.
pub(super) fn deal(plan: &Plan, s: i32, r: &mut Rng, mut left: Vec<usize>, cells: impl Fn(usize) -> i32, entry: &HashSet<usize>, hall: impl Fn(usize) -> bool) -> Vec<(usize, Room)> {
    let mut all = vec![];
    if usage(plan, s) == "shop" {
        let mut trades: Vec<Trade> = plan.b.signs.iter().filter_map(|s| Trade::of(&s.0)).collect();
        trades.dedup();
        if trades.is_empty() {
            trades.push(*r.pick(&[Clothes, Food, Books, Radios, Gifts]));
        }
        let mut next = trades.into_iter().cycle();
        let first = next.next().unwrap();
        all.push((left.remove(0), Room::Shop(first)));
        // Not where one comes in from the street.
        if left.len() > 1 && let Some(n) = left.iter().rposition(|k| !entry.contains(k)) {
            all.push((left.remove(n), Room::Toilet));
        }
        for (n, k) in left.into_iter().enumerate() {
            let what = match () {
                _ if cells(k) >= 9 && (entry.contains(&k) || n == 0) => Room::Shop(next.next().unwrap()),
                _ if hall(k) => Room::Passage,
                _ if n == 1 => *r.pick(&[Room::Office, Room::Kitchen]),
                _ => Room::Stock,
            };
            all.push((k, what));
        }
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
            Room::Lobby => {
                if let Some(p) = self.till(out, room) {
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
    fn till(&mut self, out: &mut Built, room: usize) -> Option<Put> {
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
        [1.0, 0.0].into_iter().find_map(|slack| all.iter().take(60).find_map(|(_, k, t)| self.place(out, *k, "shop_counter", *t, slack)))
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

    fn shop(&mut self, out: &mut Built, room: usize, s: i32, trade: Trade, area: f32) {
        if let Some(p) = self.till(out, room) {
            // It faces whoever stood behind it.
            let q = part(&p, 0.35, 0.95);
            if self.r.chance(0.7) {
                self.thing(room, "cash_register", q.pos + Vec3::Y * 0.92, Quat::from_rotation_y(p.yaw + PI), Vec3::ONE);
            } else {
                self.drop(s, room, "cash_register", p.spot.c + p.spot.d.perp() * 0.75, false);
            }
            let on: &[&'static str] = if trade == Cafe { &["coffee_machine", "plates", "mug"] } else { &["magazines", "mug", "telephone"] };
            self.lay(out, &part(&p, -1.0, 0.3), on, true);
            if trade == Cafe {
                for x in [-0.7, 0.7] {
                    let n = p.spot.d.perp();
                    self.stand(out, s, room, "bar_stool", p.spot.c + p.spot.d * x + n * 0.55, n);
                }
            }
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
            Cafe => {
                for _ in 0..some(10.0, 8.0) {
                    self.dine(out, room, s);
                }
                self.along(out, room, "drinks_cooler");
                self.shelved(out, room, trade.stock());
                for _ in 0..some(25.0, 4.0) {
                    self.hang(room, "painting", [0.43, 0.32, 0.03], 1.6);
                }
                self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.9);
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
        if trade != Cafe && trade != Salon {
            for _ in 0..some(40.0, 3.0) {
                self.hang(room, "sale_poster", [0.43, 0.3, 0.02], 1.8);
            }
        }
    }
}
