// SPDX-License-Identifier: MIT
// Appended to the embedded quest harness in the private CLI build only.
// Each request is five bytes (kind, permanent room ID, x, y, input power).
// The game receives no expected outcomes.
#[test]
fn rgb_observe() {
    let requests = include_bytes!("requests.bin");
    let mut doors = std::collections::HashMap::new();
    let mut keepers = Vec::new();
    for (index, request) in requests.chunks_exact(5).enumerate() {
        let [kind, room, x, y, power]: [u8; 5] = request.try_into().unwrap();
        if kind == 1 {
            doors.insert([room, x, y], index);
        } else {
            keepers.push((index, [room, x, y, power, power, 0]));
        }
    }
    let periods = |port: &Port| port.sounds.borrow().iter().map(|s| s.1).collect::<Vec<_>>();
    visit_doors(|key, power, cleared, open, port| {
        if let Some(index) = doors.get(&key) {
            println!(
                "RGB_CASE [{index},{power},{cleared},{open},null,{:?}]",
                periods(port)
            );
        }
    });
    let world = world();
    for (index, saved) in keepers {
        let port = Port::default();
        let (room, power, _, _) = run(&world, &port, saved, &[A]);
        println!(
            "RGB_CASE [{index},{},false,false,[{room},{power}],{:?}]",
            saved[3],
            periods(&port)
        );
    }
}
