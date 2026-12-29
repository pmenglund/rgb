// SPDX-License-Identifier: MIT
use rgb_rom::audio::{compile, Compiled};
use serde_json::{json, Value};

fn source() -> (Value, Value) {
    let world = serde_json::from_slice(include_bytes!(
        "../../../examples/pressure-plate-rom/templates/objects/assets/studio.json"
    ))
    .unwrap();
    let book = serde_json::from_slice(include_bytes!(
        "../../../examples/pressure-plate-rom/templates/objects/assets/audio.json"
    ))
    .unwrap();
    (world, book)
}
fn pack(w: &Value, b: &Value) -> Compiled {
    compile(w, &serde_json::to_vec(b).unwrap(), 16384, &[]).unwrap()
}
#[test]
fn permanent_room_and_placement_ids_resolve_to_the_final_order() {
    let (mut w, mut b) = source();
    let mut draft = b["sounds"][0].clone();
    draft["id"] = json!("unused");
    draft["steps"] = json!([]);
    b["sounds"].as_array_mut().unwrap().push(draft);
    let list = b["bindings"].as_array_mut().unwrap();
    list.push(json!({"target":"room:1","event":"enter","sound":"hit"}));
    list.push(json!({"target":"object:door","event":"success","sound":"denied"}));
    list.push(json!({"target":"instance:exit0","event":"success","sound":""}));
    let a = pack(&w, &b);
    assert_eq!(a.report["assets"]["unused"]["offset"], 0);
    assert_eq!(&a.bytes[10..12], &[0, 0]);
    assert_eq!(
        a.bytes[100],
        a.report["assets"]["denied"]["offset"].as_u64().unwrap() as u8
    );
    assert_eq!(a.bytes, pack(&w, &b).bytes);
    b["sounds"][0]["name"] = json!("Edited label");
    assert_eq!(a.bytes, pack(&w, &b).bytes);
    w["rooms"].as_array_mut().unwrap().swap(0, 1);
    let c = pack(&w, &b);
    assert_eq!(a.bytes[90..180], c.bytes[..90]);
    assert_eq!(a.bytes[..90], c.bytes[90..180]);
    let door = w["rooms"][1]["objects"].as_array_mut().unwrap().remove(0);
    w["rooms"][0]["objects"].as_array_mut().unwrap().push(door);
    assert_eq!(&pack(&w, &b).bytes[30..32], &[0, 0]);
}
#[test]
fn invalid_sources_are_rejected_before_publication() {
    let (w, b) = source();
    let rejects =
        |a: &Value| assert!(compile(&w, &serde_json::to_vec(a).unwrap(), 16384, &[]).is_err());
    for (path, value) in [
        ("/version", json!(2)),
        ("/sounds/0/steps", json!([])),
        ("/sounds/0/steps/0/ticks", json!(0)),
        ("/sounds/0/steps/0/pitch", json!(2048)),
        ("/sounds/0/steps/0/voice/wave/0", json!(16)),
        ("/sounds/0/id", json!("hit")),
        ("/bindings/0/sound", json!("gone")),
        ("/bindings/1/event", json!("move")),
        ("/bindings/0/target", json!("object:guard")),
    ] {
        let mut invalid = b.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        rejects(&invalid);
    }
    assert!(compile(&w, &[0; 1048577], 16384, &[]).is_err());
    let n = pack(&w, &b).bytes.len();
    assert!(compile(&w, &serde_json::to_vec(&b).unwrap(), n - 1, &[]).is_err());
}

#[test]
fn duplicate_songs_share_the_relocated_loop() {
    let (w, mut book) = source();
    let voice = &book["sounds"][0]["steps"][0]["voice"];
    let song = json!({"id":"a","name":"Probe","tempo":2,"instruments":[voice],
      "patterns":[{"id":"p","name":"Probe","cells":[
          {"row":0,"channel":voice["channel"],"pitch":1400,"instrument":voice["id"]}]}],
      "order":["p","p"],"loopStart":1});
    book["songs"] = json!([song, song]);
    book["songs"][1]["id"] = json!("b");
    book["bindings"] = json!([{"target":"room:0","event":"enter","music":"play:a"},
        {"target":"room:1","event":"enter","music":"play:b"}]);
    let c = pack(&w, &book);
    let assets = &c.report["assets"];
    assert_eq!(assets["a"]["offset"], assets["b"]["offset"]);
    assert_eq!(assets["b"]["bytes"], 0);
    book["songs"][1]["loopStart"] = json!(0);
    let distinct = pack(&w, &book);
    assert_ne!(
        distinct.report["assets"]["b"]["offset"],
        assets["a"]["offset"]
    );
}
