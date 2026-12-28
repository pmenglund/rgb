// SPDX-License-Identifier: MIT
//! Compare the game's observations with a separate, game-owned specification.
use crate::common;
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

pub const FILE: &str = "tests/rules/expectations.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    version: u8,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    room: u8,
    x: u8,
    y: u8,
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Expect {
    Door {
        target: u8,
        #[serde(default)]
        require_on: Vec<u8>,
        #[serde(default)]
        require_off: Vec<u8>,
        locked_period: Option<u16>,
    },
    Keeper {
        power: u8,
        after: u8,
        period: u16,
    },
}

enum Outcome {
    Door {
        target: u8,
        masks: [u8; 2],
        extra: [u8; 2],
        locked_period: Option<u16>,
    },
    Keeper {
        after: u8,
        period: u16,
    },
}

pub(super) struct Check {
    request: [u8; 5],
    room_name: String,
    slot: usize,
    target: Option<u8>,
    outcome: Outcome,
    seen: usize,
}

fn lamps(values: &[u8]) -> Result<u8> {
    let mut mask = 0;
    for &lamp in values {
        ensure!((1..=8).contains(&lamp), "lamp {lamp} outside 1–8");
        let bit = 1 << (lamp - 1);
        ensure!(mask & bit == 0, "duplicate lamp {lamp}");
        mask |= bit;
    }
    Ok(mask)
}

fn locate(rooms: &[Value], case: Case) -> Result<Check> {
    let Case { room, x, y, expect } = case;
    let id = |(i, r): (usize, &Value)| r["id"].as_u64().unwrap_or(i as u64) as u8;
    let (_, level) = rooms
        .iter()
        .enumerate()
        .find(|r| id(*r) == room)
        .with_context(|| format!("missing room ID {room}"))?;
    let name = level["name"].as_str().context("missing room name")?;
    let (slot, actor) = level["objects"]
        .as_array()
        .context("missing objects")?
        .iter()
        .enumerate()
        .find(|(_, a)| a["x"] == x && a["y"] == y)
        .with_context(|| format!("no placement in {name} at ({x}, {y})"))?;
    let (request, target, outcome) = match expect {
        Expect::Door {
            target,
            require_on,
            require_off,
            locked_period,
        } => {
            ensure!(
                actor["kind"] == "door",
                "expected a door in {name} at ({x}, {y})"
            );
            let actual = rooms
                .iter()
                .enumerate()
                .find(|(_, r)| r["name"] == actor["target"])
                .map(id)
                .context("missing door target")?;
            let masks = [
                actor["need"].as_u64().unwrap() as u8,
                actor["give"].as_u64().unwrap() as u8,
            ];
            let extra = [lamps(&require_on)?, lamps(&require_off)?];
            ensure!(
                extra[0] & extra[1] == 0,
                "a lamp cannot be required both on and off"
            );
            if let Some(period) = locked_period {
                ensure!(period <= 2047, "period must be 0–2047");
                ensure!(
                    masks != [0, 0] || extra != [0, 0],
                    "no locked state to check"
                );
            }
            (
                [1, room, x, y, 0],
                Some(actual),
                Outcome::Door {
                    target,
                    masks,
                    extra,
                    locked_period,
                },
            )
        }
        Expect::Keeper {
            power,
            after,
            period,
        } => {
            ensure!(
                actor["kind"] == "npc",
                "expected a keeper in {name} at ({x}, {y})"
            );
            ensure!(period <= 2047, "period must be 0–2047");
            (
                [4, room, x, y, power],
                None,
                Outcome::Keeper { after, period },
            )
        }
    };
    Ok(Check {
        request,
        room_name: name.to_owned(),
        slot,
        target,
        outcome,
        seen: 0,
    })
}

pub(super) fn load(rooms: &[Value]) -> Result<Vec<Check>> {
    for folder in ["tests", "tests/rules"] {
        ensure!(!Path::new(folder).is_symlink(), "linked folder {folder}");
    }
    if !common::exists(Path::new(FILE))? {
        return Ok(Vec::new());
    }
    let suite: Suite = serde_json::from_value(common::json_file(FILE, 65536)?)?;
    ensure!(suite.version == 1, "expected version 1");
    ensure!((1..=64).contains(&suite.cases.len()), "expected 1–64 cases");
    let mut checks = Vec::new();
    for (i, case) in suite.cases.into_iter().enumerate() {
        let check = locate(rooms, case).with_context(|| format!("case {}", i + 1))?;
        ensure!(
            !checks.iter().any(|c: &Check| c.request == check.request),
            "duplicate placement and input in case {}",
            i + 1
        );
        checks.push(check);
    }
    Ok(checks)
}

pub(super) fn requests(checks: &[Check]) -> Vec<u8> {
    checks.iter().flat_map(|c| c.request).collect()
}

// Index, starting power, cleared masks, entered door, keeper state, pulse periods.
#[derive(Deserialize)]
struct Sample(usize, u8, bool, bool, Option<[u8; 2]>, Vec<u16>);

impl Check {
    fn count(&self) -> usize {
        if self.target.is_some() {
            512
        } else {
            1
        }
    }

    fn compare(&mut self, sample: Sample, rules: bool) -> Result<Option<Value>> {
        let Sample(index, power, cleared, open, state, periods) = sample;
        let [_, room, x, y, input] = self.request;
        ensure!(
            self.seen < self.count(),
            "repeated observation for case {}",
            index + 1
        );
        let case = index + 1;
        let number = self.seen;
        self.seen += 1;
        let mismatch = |interaction: bool, expected: String, actual: String| {
            let kind = if self.target.is_some() {
                "door"
            } else {
                "keeper"
            };
            let symbol = match (rules, interaction) {
                (true, true) => "src/rules.rs · interaction",
                (true, false) => "src/rules.rs · requirement",
                (false, true) => "src/interaction.rs · interact",
                (false, false) => "src/interaction.rs · powered",
            };
            let context = if self.target.is_some() {
                let masks = if cleared { "cleared" } else { "authored" };
                format!("Power {power} · {masks} masks")
            } else {
                format!("Starting power {power}")
            };
            let message = format!(
                "{} · {kind} at ({x}, {y}) · case {case}\nExpected {expected}. Observed {actual}.\n{context}\nCheck {symbol} and {FILE}.",
                self.room_name
            );
            Some(json!({"version":2,"passed":false,"message":message,
                "expectation":{"case":case,"room":room,"slot":self.slot,"kind":kind,"target":self.target,
                "x":x,"y":y,"power":power,"cleared":cleared,"interaction":interaction,"expected":expected,"actual":actual}}))
        };
        let sound = match self.outcome {
            Outcome::Door {
                target,
                masks,
                extra,
                locked_period,
            } => {
                ensure!(
                    state.is_none() && power == number as u8 && cleared == (number >= 256),
                    "unexpected door sample in case {case}"
                );
                let [mut on, mut off] = extra;
                if !cleared {
                    on |= masks[0];
                    off |= masks[1];
                }
                let allowed = power & on == on && power & off == 0;
                let destination = self.target.context("missing door destination")?;
                if allowed != open || (open && destination != target) {
                    let describe = |entered: bool, id: u8| {
                        if entered {
                            format!("entry into room ID {id}")
                        } else {
                            "a locked door".to_owned()
                        }
                    };
                    return Ok(mismatch(
                        false,
                        describe(allowed, target),
                        describe(open, destination),
                    ));
                }
                if open {
                    None
                } else {
                    locked_period
                }
            }
            Outcome::Keeper { after, period } => {
                ensure!(
                    !open && !cleared && power == input,
                    "unexpected keeper sample in case {case}"
                );
                let [actual_room, actual_power] = state.context("missing keeper sample")?;
                if [room, after] != [actual_room, actual_power] {
                    return Ok(mismatch(
                        true,
                        format!("power {after} in room ID {room}"),
                        format!("power {actual_power} in room ID {actual_room}"),
                    ));
                }
                Some(period)
            }
        };
        if let Some(period) = sound {
            if periods != [period] {
                let actual = match periods.as_slice() {
                    [] => "silence".into(),
                    [p] => format!("period {p}"),
                    _ => format!("periods {periods:?}"),
                };
                return Ok(mismatch(
                    true,
                    format!("one pulse with period {period}"),
                    actual,
                ));
            }
        }
        Ok(None)
    }
}

pub(super) fn evaluate(
    checks: &mut [Check],
    out: &str,
    rules: bool,
    report: &mut Value,
) -> Result<()> {
    for line in out.lines().filter_map(|l| l.strip_prefix("RGB_CASE ")) {
        let sample: Sample = serde_json::from_str(line)?;
        let check = checks.get_mut(sample.0).context("unknown rule case")?;
        if let Some(failure) = check.compare(sample, rules)? {
            *report = failure;
            return Ok(());
        }
    }
    if let Some(i) = checks.iter().position(|c| c.seen != c.count()) {
        bail!("incomplete observations for case {}", i + 1);
    }
    if !checks.is_empty() {
        let total: usize = checks.iter().map(Check::count).sum();
        report["version"] = json!(2);
        report["expectations"] = json!(checks.len());
        report["observations"] = json!(total);
        let noun = if checks.len() == 1 {
            "rule case"
        } else {
            "rule cases"
        };
        let units = if total == 1 {
            "observation"
        } else {
            "observations"
        };
        report["message"] = json!(format!(
            "{}\n{} {noun} · {total} {units}",
            report["message"].as_str().unwrap(),
            checks.len()
        ));
    }
    Ok(())
}
