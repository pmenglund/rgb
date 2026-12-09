//! Untrusted descriptor validation and per-picture publication checks.
use crate::{Field, Game, Objects};
use rgb_emulator::{Machine, Writes};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    U8,
    U16le,
    Bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    name: String,
    #[serde(rename = "type")]
    kind: Kind,
    offset: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    name: String,
    fields: Vec<Member>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Counter {
    #[serde(rename = "type")]
    kind: Kind,
    offset: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    version: u32,
    rom_sha256: String,
    symbol: String,
    address: u16,
    slot_size: u8,
    fields: Option<Vec<Member>>,
    objects: Option<Vec<Group>>,
    game_update: Option<Counter>,
}
pub(crate) struct Inspection {
    version: u8,
    base: u16,
    size: u16,
    counter: usize,
    groups: Vec<Group>,
    last: Option<u8>,
}

fn name(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
}

impl Inspection {
    pub fn parse(bytes: Option<&[u8]>, rom: &str) -> Result<Self, &'static str> {
        let bytes = bytes.ok_or("missing_descriptor")?;
        if bytes.len() > 65536 {
            return Err("invalid_layout");
        }
        let spec: Layout = serde_json::from_slice(bytes).map_err(|_| "invalid_layout")?;
        if spec.rom_sha256 != rom {
            return Err("digest_mismatch");
        }
        let size = u16::from(spec.slot_size);
        if !name(&spec.symbol)
            || size == 0
            || !(0xc000..=0xd000 - 1 - 2 * size).contains(&spec.address)
        {
            return Err("invalid_layout");
        }
        let (groups, counter) = match (spec.version, spec.fields, spec.objects, spec.game_update) {
            (1, Some(fields), None, None) => {
                let counter = fields
                    .iter()
                    .find(|f| f.name == "game_update" && f.kind == Kind::U16le)
                    .ok_or("invalid_layout")?
                    .offset;
                (
                    vec![Group {
                        name: "game".into(),
                        fields,
                    }],
                    counter,
                )
            }
            (
                2,
                None,
                Some(groups),
                Some(Counter {
                    kind: Kind::U16le,
                    offset,
                }),
            ) => (groups, offset),
            (1 | 2, ..) => return Err("invalid_layout"),
            _ => return Err("unsupported_schema"),
        };
        let mut used = vec![false; size as usize];
        let mut reserve = |offset: u8, kind: Kind| {
            let start = usize::from(offset);
            let width = if kind == Kind::U16le { 2 } else { 1 };
            let slots = used.get_mut(start..start + width).ok_or("invalid_layout")?;
            if slots.contains(&true) {
                return Err("invalid_layout");
            }
            slots.fill(true);
            Ok(())
        };
        if spec.version == 2 {
            reserve(counter, Kind::U16le)?;
        }
        let mut names = HashSet::new();
        if groups.is_empty() {
            return Err("invalid_layout");
        }
        for g in &groups {
            if !name(&g.name) || !names.insert(&g.name) || g.fields.is_empty() {
                return Err("invalid_layout");
            }
            let mut fields = HashSet::new();
            for f in &g.fields {
                if !name(&f.name) || !fields.insert(&f.name) {
                    return Err("invalid_layout");
                }
                reserve(f.offset, f.kind)?;
            }
        }
        Ok(Self {
            version: spec.version as u8,
            base: spec.address,
            size,
            counter: counter.into(),
            groups,
            last: None,
        })
    }

    pub fn attach(&mut self, m: &mut Machine) {
        self.last = None;
        assert!(m.watch_wram(self.base, 1 + 2 * self.size));
    }

    pub fn observe(&mut self, frame: u64, cycle: u64, writes: &Writes) -> Game {
        match self.decode(frame, cycle, writes) {
            Ok(game) => game,
            Err(reason) => {
                // A missing or invalid interval breaks the chain of known
                // selectors. Re-establish it on the next complete commit.
                self.last = None;
                Game::unavailable(reason)
            }
        }
    }

    fn decode(&mut self, frame: u64, cycle: u64, writes: &Writes) -> Result<Game, &'static str> {
        if writes.overflow {
            return Err("ambiguous_commit");
        }
        let mut commits = writes.events.iter().filter(|w| w.address == self.base);
        let commit = commits.next().ok_or("absent_publication")?;
        if commits.next().is_some() {
            return Err("ambiguous_commit");
        }
        // A VBlank can be aborted by disabling the LCD. Its writes cannot
        // describe a later picture following a new LCD startup.
        if commit.mode != 1
            || commit.frame != frame
            || commit.cycle >= cycle
            || cycle - commit.cycle > 4560
        {
            return Err("absent_publication");
        }
        if !matches!(commit.value, 0xa0 | 0xa1) {
            return Err("invalid_selector");
        }
        if self.last == Some(commit.value) {
            return Err("ambiguous_commit");
        }
        let start = self.base + 1 + u16::from(commit.value & 1) * self.size;
        let mut slot = vec![0; self.size as usize];
        let mut written = vec![false; self.size as usize];
        for write in &writes.events {
            if (start..start + self.size).contains(&write.address) {
                if write.cycle >= commit.cycle || write.frame != frame {
                    return Err("partial_update");
                }
                let i = (write.address - start) as usize;
                slot[i] = write.value;
                written[i] = true;
            }
        }
        if !written[self.counter..self.counter + 2].iter().all(|b| *b) {
            return Err("partial_update");
        }
        let word = |n: usize| u16::from_le_bytes([slot[n], slot[n + 1]]);
        let mut objects = Objects::new();
        for group in &self.groups {
            let mut fields = BTreeMap::new();
            for member in &group.fields {
                let n = member.offset as usize;
                if !written[n] || (member.kind == Kind::U16le && !written[n + 1]) {
                    return Err("partial_update");
                }
                let value = match member.kind {
                    Kind::U8 => Field::U8(slot[n]),
                    Kind::U16le => Field::U16le(word(n)),
                    Kind::Bool if slot[n] <= 1 => Field::Bool(slot[n] != 0),
                    Kind::Bool => return Err("invalid_boolean"),
                };
                fields.insert(member.name.clone(), value);
            }
            objects.insert(group.name.clone(), fields);
        }
        self.last = Some(commit.value);
        Ok(Game::Available {
            available: true,
            schema: self.version,
            game_update: word(self.counter),
            objects,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgb_emulator::Write;
    use serde_json::{Value, json};

    fn named() -> Value {
        serde_json::from_str(include_str!(
            "../../../compatibility/rgb-pocket/named.inspect.json"
        ))
        .unwrap()
    }
    fn layout(value: &Value) -> Result<Inspection, &'static str> {
        Inspection::parse(Some(&serde_json::to_vec(value).unwrap()), &"1".repeat(64))
    }
    fn events(update: u16) -> Writes {
        let slot = update as u8 & 1;
        let [lo, hi] = update.to_le_bytes();
        let events = [lo, hi, 7, 9, 1, 0xa0 | slot]
            .into_iter()
            .enumerate()
            .map(|(n, value)| Write {
                frame: 1,
                cycle: 66000 + n as u64 * 4,
                mode: 1,
                line: 144,
                address: if n == 5 {
                    0xc100
                } else {
                    0xc101 + 5 * u16::from(slot) + n as u16
                },
                value,
            })
            .collect();
        Writes {
            events,
            overflow: false,
        }
    }
    #[test]
    fn rejects_invalid_layouts_before_touching_ram() {
        for (pointer, replacement, reason) in [
            ("/version", json!(99), "unsupported_schema"),
            ("/rom_sha256", json!("other"), "digest_mismatch"),
            ("/slot_size", json!(0), "invalid_layout"),
            ("/slot_size", json!(256), "invalid_layout"),
            ("/address", json!(0xcff6), "invalid_layout"),
            ("/address", json!(65536), "invalid_layout"),
            ("/objects/0/fields/0/type", json!("i8"), "invalid_layout"),
            ("/objects/0/fields/0/offset", json!(1), "invalid_layout"),
            ("/objects/0/fields/0/offset", json!(255), "invalid_layout"),
            ("/objects/0/fields/0/offset", json!(-1), "invalid_layout"),
            ("/objects/0/fields/0/name", json!("y"), "invalid_layout"),
            ("/objects/1/name", json!("player"), "invalid_layout"),
            ("/objects/1/name", json!("door.x"), "invalid_layout"),
            ("/game_update/offset", json!(4), "invalid_layout"),
        ] {
            let mut d = named();
            *d.pointer_mut(pointer).unwrap() = replacement;
            assert_eq!(layout(&d).err(), Some(reason), "{pointer}");
        }
    }

    #[test]
    fn missing_late_partial_double_and_malformed_commits_never_reuse_state() {
        for (case, reason) in [
            ("missing", "absent_publication"),
            ("late", "absent_publication"),
            ("aborted", "absent_publication"),
            ("partial", "partial_update"),
            ("after", "partial_update"),
            ("twice", "ambiguous_commit"),
            ("overflow", "ambiguous_commit"),
            ("selector", "invalid_selector"),
            ("boolean", "invalid_boolean"),
            ("same_slot", "ambiguous_commit"),
        ] {
            let mut d = layout(&named()).unwrap();
            assert!(d.decode(1, 70224, &events(0)).is_ok());
            let mut w = events(1);
            match case {
                "missing" => w.events.clear(),
                "late" => w.events[5].mode = 2,
                "aborted" => w.events[5].cycle = 60000,
                "partial" => {
                    w.events.remove(1);
                }
                "after" => w.events[2].cycle = 66024,
                "twice" => w.events.push(w.events[5]),
                "overflow" => w.overflow = true,
                "selector" => w.events[5].value = 0xaf,
                "boolean" => w.events[4].value = 2,
                "same_slot" => w = events(2),
                _ => unreachable!(),
            }
            assert_eq!(d.observe(1, 70224, &w), Game::unavailable(reason), "{case}");
            assert!(
                matches!(
                    d.observe(1, 70224, &events(2)),
                    Game::Available { game_update: 2, .. }
                ),
                "recovery after {case}"
            );
        }
    }

    #[test]
    fn v1_preserves_names_and_counter_rollover_is_independent_of_frame() {
        let mut v1: Value = serde_json::from_str(include_str!(
            "../../../examples/pressure-plate-rom/inspect-fields.json"
        ))
        .unwrap();
        v1["rom_sha256"] = json!("1".repeat(64));
        v1["address"] = json!(0xc100);
        let mut d = layout(&v1).unwrap();
        for n in [65535, 0, 1] {
            let Game::Available {
                objects,
                game_update,
                schema,
                ..
            } = d.observe(1, 70224, &events(n))
            else {
                panic!("v1 unavailable")
            };
            assert_eq!((game_update, schema), (n, 1));
            assert_eq!(objects["game"]["player_x"], Field::U8(7));
            assert_eq!(objects["game"]["door_open"], Field::Bool(true));
            assert_eq!(objects["game"]["game_update"], Field::U16le(n));
        }
    }
}
