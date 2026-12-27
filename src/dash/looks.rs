//! The dashes there are, which of them are on the dial, and in which order: what the settings keep, the checks
//! before anything goes to the dial, and what the window is told.
//!
//! Cairn's own are not in here. They are always there, see [`pages`], and their names are taken.

use super::board::{self, Board, FILM, Item, MOST_ITEMS, MOST_PAGES, Page, ROOM};
use super::film::{self, Shape};
use super::parts::Part;
use super::{glass, hex, pages};
use serde::{Deserialize, Deserializer, Serialize};

/// The background is an item too.
pub const MOST_PARTS: usize = MOST_ITEMS - 1;
pub const LONGEST_NAME: usize = 20;
pub const MOST_OWN: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Look {
    pub name: String,
    pub parts: Vec<Part>,
}

impl Look {
    fn items(&self) -> Result<Vec<Item>, String> {
        self.parts.iter().map(Part::item).collect()
    }

    fn page(&self) -> Result<Page, String> {
        let mut items = vec![board::clear()];
        items.extend(self.items()?);
        // The dial draws the first one that changed, so after a film nothing else would ever have its turn.
        items.sort_by_key(|i| i.bytes[0] == FILM);
        Ok(Page { name: self.name.clone(), items })
    }

    fn has_film(&self) -> bool {
        self.parts.contains(&Part::Film)
    }

    /// A board with this dash and nothing else, for the window.
    fn alone(&self) -> Result<String, String> {
        Ok(hex(&board::board(&[self.page()?], None)?.bytes))
    }

    /// Everything that can be wrong with it by itself.
    fn check(&self) -> Result<(), String> {
        let (name, n) = (&self.name, self.parts.len());
        if name.trim().is_empty() {
            return Err("The dash has no name.".into());
        }
        if name.chars().count() > LONGEST_NAME {
            return Err(format!("The name of a dash can have {LONGEST_NAME} letters at most."));
        }
        if n == 0 {
            return Err(format!("There is nothing on {name} yet."));
        }
        if n > MOST_PARTS {
            return Err(format!("{name} has {n} items, and a dash can have {MOST_PARTS}."));
        }
        match self.items()?.iter().position(glass::hidden) {
            Some(n) => Err(format!("{} is partly outside the round glass.", self.parts[n].name())),
            None => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Looks {
    /// The ones made in the window.
    pub own: Vec<Look>,
    /// The names of those on the dial, in the order a press goes through them. See [`Looks::names`].
    pub shown: Vec<String>,
    /// The name of the figure that spins.
    #[serde(default)]
    pub shape: String,
    /// Whether the dial can draw it: it has our program that knows how, and the figures. The app says so.
    #[serde(skip)]
    pub films: bool,
}

/// What the worker needs to know of all this.
#[derive(Clone, Debug)]
pub struct Shown {
    pub board: Vec<u8>,
    pub shape: &'static Shape,
}

impl Default for Looks {
    fn default() -> Looks {
        Looks {
            own: Vec::new(),
            shown: pages::all().into_iter().take(pages::FIRST).map(|l| l.name).collect(),
            shape: film::SHAPES[0].name.into(),
            films: false,
        }
    }
}

/// What the window is told about one dash.
#[derive(Serialize)]
pub struct LookView {
    #[serde(flatten)]
    look: Look,
    own: bool,
    on: bool,
    /// Why it cannot go on the dial as well, if it is not on it.
    why: Option<String>,
    /// A board with this dash alone, to draw it from.
    board: String,
}

#[derive(Serialize)]
pub struct View {
    /// The ones on the dial first, in their order.
    looks: Vec<LookView>,
    /// Bytes on the dial for all dashes, and how many of them are free.
    room: usize,
    free: usize,
    /// Cairn's own that are on the dial until someone chooses others.
    first: Vec<String>,
    shape: &'static str,
}

/// What the window is told about a dash that is being changed.
#[derive(Serialize)]
pub struct Drafted {
    /// Missing when it cannot be drawn at all.
    board: Option<String>,
    /// Where each part is: left, top, right and bottom.
    rooms: Vec<[i32; 4]>,
    /// Why it cannot be kept as it is.
    problem: Option<String>,
    /// Something to know, which does not stop it.
    note: Option<String>,
    /// Bytes that would be free on the dial, if it is there.
    free: Option<usize>,
}

impl Looks {
    fn find(&self, name: &str) -> Option<Look> {
        self.own
            .iter()
            .find(|l| l.name == name)
            .cloned()
            .or_else(|| pages::all().into_iter().find(|l| l.name == name))
    }

    /// The dashes on the dial. While it cannot draw a figure, the rings stand in for Cairn's own dash with one,
    /// and the others with one are left out. They stay in the settings.
    pub fn names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for name in &self.shown {
            let name = if !self.films && name == pages::SPINNER { pages::INSTEAD } else { name };
            let can = self.films || !self.find(name).is_some_and(|l| l.has_film());
            if can && !(name == pages::INSTEAD && names.iter().any(|n| n == name)) {
                names.push(name.to_string());
            }
        }
        names
    }

    /// Now that the dial has the figures, their dash takes the place of the rings.
    pub fn spin(&mut self) {
        if !self.shown.iter().any(|n| n == pages::SPINNER) {
            for name in self.shown.iter_mut().filter(|n| *n == pages::INSTEAD) {
                *name = pages::SPINNER.into();
            }
        }
    }

    /// The page of the volume by itself, for the window.
    pub fn volume() -> String {
        pages::volume().alone().expect("a test packs it")
    }

    /// Goes through everything and packs what is on the dial. An error says in plain words what is wrong, and
    /// nothing may be kept or sent then.
    pub fn check(&self) -> Result<Board, String> {
        if self.own.len() > MOST_OWN {
            return Err(format!("Cairn keeps {MOST_OWN} dashes of your own. Delete one first."));
        }
        let mut names: Vec<String> = pages::all().into_iter().map(|l| l.name.to_lowercase()).collect();
        for l in &self.own {
            l.check()?;
            let name = l.name.to_lowercase();
            if names.contains(&name) {
                return Err(format!(
                    "There is a dash called {} already. Give this one another name.",
                    l.name
                ));
            }
            names.push(name);
        }
        self.pack()
    }

    /// The board of the ones on the dial.
    fn pack(&self) -> Result<Board, String> {
        let names = self.names();
        if names.is_empty() {
            return Err("The dial needs one dash at least.".into());
        }
        if names.len() > MOST_PAGES {
            return Err(format!("There are {MOST_PAGES} on the dial, which is the most it takes."));
        }
        let page = |(n, name): (usize, &String)| {
            if names[..n].contains(name) {
                return Err(format!("{name} is on the dial already."));
            }
            self.find(name).ok_or_else(|| format!("There is no dash called {name}."))?.page()
        };
        let shown = names.iter().enumerate().map(page).collect::<Result<Vec<_>, _>>()?;
        board::board(&shown, Some(&pages::volume().page()?))
    }

    /// For the dial. Settings that went wrong give Cairn's own.
    pub fn board(&self) -> Board {
        self.check().or_else(|_| self.ours().check()).expect("a test makes sure that our own fit")
    }

    /// Cairn's own on this dial.
    fn ours(&self) -> Looks {
        Looks { films: self.films, ..Looks::default() }
    }

    pub fn to_show(&self) -> Shown {
        Shown { board: self.board().bytes, shape: film::shape(&self.shape) }
    }

    /// Takes out what does not hold, so that a damaged file costs no more than the dash that is broken.
    fn tidy(&mut self) {
        let mut all = std::mem::take(&mut self.own);
        for mut l in all.drain(..) {
            l.name = l.name.trim().into();
            self.own.push(l);
            let alone = Looks { own: self.own.clone(), ..Looks::default() };
            if alone.check().is_err() {
                self.own.pop();
            }
        }
        self.shown.retain(|name| self.own.iter().chain(&pages::all()).any(|l| l.name == *name));
        if self.check().is_err() {
            self.shown = Looks::default().shown;
        }
    }

    /// Reads them from the settings file, whatever is there.
    pub fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Looks, D::Error> {
        let value = serde_json::Value::deserialize(d)?;
        fn each<T: serde::de::DeserializeOwned>(list: &serde_json::Value) -> Vec<T> {
            let list = list.as_array().into_iter().flatten();
            list.filter_map(|v| serde_json::from_value(v.clone()).ok()).collect()
        }
        let shape = film::shape(value["shape"].as_str().unwrap_or_default()).name.into();
        let mut looks = Looks { own: each(&value["own"]), shown: each(&value["shown"]), shape, films: false };
        looks.tidy();
        Ok(looks)
    }

    pub fn view(&self) -> View {
        let (names, mut rest) = (self.names(), self.own.clone());
        rest.extend(pages::all().into_iter().filter(|l| self.films || !l.has_film()));
        rest.retain(|l| !names.contains(&l.name));
        let on = names.iter().filter_map(|name| self.find(name)).map(|l| (l, true));
        let looks = on.chain(rest.into_iter().map(|l| (l, false))).map(|(look, on)| {
            let mut more = self.clone();
            more.shown.push(look.name.clone());
            LookView {
                own: self.own.contains(&look),
                on,
                why: if on {
                    None
                } else if look.has_film() && !self.films {
                    Some("The dial does not have the figures yet.".into())
                } else {
                    more.pack().err()
                },
                board: look.alone().unwrap_or_default(),
                look,
            }
        });
        View {
            looks: looks.collect(),
            room: ROOM,
            free: self.board().free,
            first: self.ours().names(),
            shape: film::shape(&self.shape).name,
        }
    }

    /// Looks at a dash that is not kept yet. `old` is the name it was opened with, if it is not new.
    pub fn draft(&self, old: Option<&str>, look: &Look) -> Drafted {
        let look = Look { name: look.name.trim().into(), parts: look.parts.clone() };
        let next = self.with(old, look.clone());
        let on = next.names().contains(&look.name);
        let packed = next.check();
        let items = look.items().unwrap_or_default();
        let note = glass::crossing(&items).map(|(a, b)| {
            let [a, b] = [a, b].map(|n| look.parts[n].name());
            format!(
                "{a} and {b} lie over each other. On the dial, the one that changed last covers the other."
            )
        });
        Drafted {
            board: look.alone().ok(),
            rooms: items.iter().map(glass::room).collect(),
            free: packed.as_ref().ok().filter(|_| on).map(|b| b.free),
            problem: packed.err(),
            note,
        }
    }

    /// With a dash added, or changed where it was. A new name goes along to the dial.
    fn with(&self, old: Option<&str>, look: Look) -> Looks {
        let mut next = self.clone();
        let at = next.own.iter().position(|l| Some(l.name.as_str()) == old);
        if let Some(at) = at {
            for name in next.shown.iter_mut().filter(|n| Some(n.as_str()) == old) {
                name.clone_from(&look.name);
            }
            next.own[at] = look;
        } else {
            next.own.push(look);
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::parts::{Share, Stands};

    fn bar(x: u8, y: u8) -> Part {
        Part::Bar { x, y, wide: 60, high: 6, value: Share::Disk, colour: None }
    }
    fn look(name: &str, parts: Vec<Part>) -> Look {
        Look { name: name.into(), parts }
    }
    fn label(text: &str, y: u8) -> Part {
        Part::Label { x: 50, y, text: text.into(), large: false, colour: [255; 3] }
    }

    #[test]
    fn our_own_hold_and_nothing_on_them_lies_over_something_else() {
        for l in pages::all().into_iter().chain([pages::volume()]) {
            l.check().unwrap();
            assert_eq!(glass::crossing(&l.items().unwrap()), None, "{}", l.name);
        }
        let v = Looks::default().view();
        assert_eq!((v.looks.len(), v.free), (6, 117));
        assert_eq!((v.looks[0].look.name.as_str(), v.looks.iter().filter(|l| l.on).count()), ("Overview", 4));
        assert!(v.looks.iter().all(|l| !l.own && l.on == l.why.is_none() && !l.board.is_empty()));
    }

    #[test]
    fn the_spinner_is_there_only_when_the_dial_can_draw_it() {
        let names = |l: &Looks| l.view().looks.iter().map(|l| l.look.name.clone()).collect::<Vec<_>>();
        let mut l = Looks { own: vec![look("Mine", vec![Part::Film])], ..Looks::default() };
        assert_eq!(l.view().first, ["Overview", "Load", "Rings", "Processor"]);
        assert!(!names(&l).contains(&"Spinner".to_string()));
        let mine = |l: &Looks| l.view().looks.into_iter().find(|l| l.own).unwrap();
        assert!(mine(&l).why.unwrap().contains("not have the figures"));
        l.shown.push("Mine".into());
        assert_eq!(l.names(), ["Overview", "Load", "Rings", "Processor"]);
        assert_eq!(board::films(&l.to_show().board), 0);
        // The settings keep what was chosen.
        l.films = true;
        assert_eq!(l.names(), ["Overview", "Load", "Spinner", "Processor", "Mine"]);
        assert_eq!((board::films(&l.to_show().board), mine(&l).on), (0b10100, true));
        assert_eq!(names(&l).len(), 8);

        let mut l = Looks { shown: vec!["Rings".into(), "Time".into()], films: true, ..Looks::default() };
        l.spin();
        assert_eq!(l.names(), ["Spinner", "Time"]);
        let mut both = Looks { shown: vec!["Rings".into(), "Spinner".into()], ..Looks::default() };
        assert_eq!(both.names(), ["Rings"]);
        both.spin();
        assert_eq!(both.shown, ["Rings", "Spinner"]);
        both.shape = "Skull".into();
        assert_eq!((both.to_show().shape.name, both.view().shape), ("Skull", "Skull"));
    }

    #[test]
    fn a_dash_of_ones_own_goes_on_the_dial() {
        let mut l = Looks { own: vec![look("Mine", vec![bar(90, 100)])], ..Looks::default() };
        l.check().unwrap();
        let v = l.view();
        let mine = v.looks.iter().find(|l| l.own).unwrap();
        assert!(!mine.on && mine.why.is_none(), "a small one fits beside ours");
        l.shown = vec!["Mine".into(), "Load".into()];
        let b = l.check().unwrap();
        assert_eq!(b.bytes[board::PAGES + 7], 2);
        assert_eq!(l.view().looks[0].look.name, "Mine");
        assert_eq!(l.board(), b);
    }

    #[test]
    fn faults_are_refused_with_a_reason() {
        let mine = |l: Look| Looks { own: vec![l], ..Looks::default() }.check().unwrap_err();
        assert!(mine(look("", vec![bar(90, 90)])).contains("no name"));
        assert!(mine(look("Load", vec![bar(90, 90)])).contains("called Load already"));
        assert!(mine(look("rings", vec![bar(90, 90)])).contains("already"));
        assert!(mine(look("Mine", vec![])).contains("nothing on Mine"));
        assert!(mine(look("Mine", vec![bar(90, 90); 24])).contains("can have 23"));
        assert!(mine(look("Mine", vec![bar(0, 0)])).contains("Bar (Disk) is partly outside"));
        assert!(mine(look(&"M".repeat(21), vec![bar(90, 90)])).contains("20 letters"));
        let shown = |names: &[&str]| {
            let shown = names.iter().map(|n| n.to_string()).collect();
            Looks { shown, ..Looks::default() }.check().unwrap_err()
        };
        assert!(shown(&[]).contains("one dash at least"));
        assert!(shown(&["Load", "Load"]).contains("already"));
        assert!(
            shown(&["Load", "Rings", "Processor", "Traffic", "Time", "Overview"])
                .contains("the most it takes")
        );
        assert!(shown(&["Load", "What"]).contains("no dash called What"));
    }

    #[test]
    fn what_does_not_fit_is_refused_before_it_is_sent() {
        let words = ["Extremely", "Wonderful", "Words that", "Take room"];
        let much = words.iter().zip([60, 90, 120, 150]).map(|(w, y)| label(w, y)).collect();
        let mut l = Looks { own: vec![look("Words", much)], ..Looks::default() };
        l.shown[3] = "Words".into();
        assert!(l.check().unwrap_err().contains("bytes more than the dial has"));
        assert_eq!(l.board(), Looks::default().check().unwrap());
        l.shown = vec!["Words".into()];
        assert!(l.check().is_ok());
    }

    #[test]
    fn a_broken_file_costs_only_what_is_broken() {
        let read = |text: &str| Looks::lenient(&mut serde_json::Deserializer::from_str(text)).unwrap();
        for text in
            ["null", "7", "{}", "[]", r#"{"own":3,"shown":"Load"}"#, r#"{"own":[],"shown":["Gone",4]}"#]
        {
            assert_eq!(read(text), Looks::default(), "{text}");
        }
        let good = serde_json::to_string(&look("Good", vec![bar(90, 100)])).unwrap();
        let l = read(&format!(
            r#"{{"own":[{{"name":"Bad","parts":[{{"kind":"cube"}}]}},{good},{good},
            {{"name":"Out","parts":[{{"kind":"claude","x":0,"y":0}}]}}],"shown":["Bad","Good","Rings"]}}"#
        ));
        assert_eq!(l.own.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Good"]);
        assert_eq!(l.shown, ["Good", "Rings"]);
        // The five that were on the dial before Load took over what Traffic shows.
        let l =
            read(&format!(r#"{{"own":[{good}],"shown":["Overview","Load","Rings","Processor","Traffic"]}}"#));
        assert_eq!((l.own.len(), l.shown), (1, Looks::default().shown));
    }

    #[test]
    fn a_draft_says_what_is_wrong_and_what_room_is_left() {
        let mut l = Looks { own: vec![look("Mine", vec![bar(90, 100)])], ..Looks::default() };
        l.shown = vec!["Mine".into()];
        let d = l.draft(Some("Mine"), &look(" New name ", vec![bar(90, 100), bar(90, 130)]));
        assert_eq!((d.problem, d.note), (None, None));
        assert_eq!(d.rooms[1], [90, 130, 150, 136]);
        // The page of the volume always takes its part: four items, the large digits and its label.
        assert_eq!(d.free, Some(ROOM - 3 * 12 - (4 * 12 + 1380 + 158)));
        let d = l.draft(None, &look("Other", vec![bar(90, 100), bar(100, 103)]));
        assert!(d.free.is_none() && d.problem.is_none() && d.note.unwrap().starts_with("Bar (Disk) and Bar"));
        let d = l.draft(None, &look("Mine", vec![bar(90, 100)]));
        assert!(d.problem.unwrap().contains("already") && d.board.is_some());
        // Nothing to draw it from, but still a reason.
        let d = l.draft(None, &look("Empty label", vec![label(" ", 90)]));
        assert!(d.board.is_none() && d.rooms.is_empty() && d.problem.unwrap().contains("no text"));
    }

    #[test]
    fn a_copy_of_each_of_ours_can_be_changed() {
        for l in pages::all() {
            let text = serde_json::to_string(&l).unwrap();
            let mut copy: Look = serde_json::from_str(&text).unwrap();
            assert_eq!(copy, l);
            copy.name.push_str(" 2");
            if let Some(Part::Number { stands, .. }) =
                copy.parts.iter_mut().find(|p| matches!(p, Part::Number { .. }))
            {
                *stands = Stands::Left;
            }
            Looks { own: vec![copy], ..Looks::default() }.check().unwrap();
        }
    }
}
