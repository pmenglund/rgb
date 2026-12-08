//! Replay one original script on the portable core and emit JSON Lines.
use rgb_hal::{Cartridge, FrameIo, Register};
use rgb_host::Host;
use rgb_vm::{Pass, Vm, Word};
use std::{env, fs};

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() < 3 {
        return Err(
            "usage: rgb-trace BYTECODE_FILE DECIMAL_ORIGIN INPUT_BYTES_CSV [INDEX=WORD ...]".into(),
        );
    }
    let bytes = fs::read(&args[0]).map_err(|e| e.to_string())?;
    let origin = args[1].parse::<u16>().map_err(|e| e.to_string())?;
    let limit = usize::from(origin) + bytes.len();
    if bytes.is_empty() || limit > 0x4000 {
        return Err("fixture must fit in fixed ROM".into());
    }
    let mut rom = vec![0; usize::from(origin)];
    rom.extend_from_slice(&bytes);
    let samples = args[2]
        .split(',')
        .map(str::parse::<u8>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let mut host = Host::new(&rom, &samples);
    let mut vm = Vm::new(0, origin);
    let mut observe_ui = false;
    let mut observe_palette = false;
    let mut observe_sgb = false;
    let mut link_peer: Option<Vec<Vec<u8>>> = None;
    let mut observe_projectiles = false;
    let mut observe_camera = false;
    let mut observe_dialog = false;
    let mut audio_ticks: Option<u8> = None;
    let mut observe_serial = false;
    let mut observe_video = false;
    let mut observe_links = false;
    let mut observe_scene = false;
    let mut observe_mapper = false;
    let mut observe_events = false;
    let mut observed_actor = None;
    for arg in &args[3..] {
        if arg == "--ui" || arg == "--ui-rtl" {
            vm.ui_mut().text_direction = u8::from(arg == "--ui-rtl");
            observe_ui = true;
            vm.ui_mut().in_speed = 2;
            vm.ui_mut().out_speed = 4;
            host.write_register(Register::LcdControl, 0xd1);
            continue;
        }
        if let Some(data) = arg.strip_prefix("--music=") {
            for byte in data.split(',') {
                vm.events_mut()
                    .queue_music(byte.parse::<u8>().map_err(|e| e.to_string())?);
            }
            continue;
        }
        if let Some(tail) = arg.strip_prefix("--update-tail=") {
            let tail: usize = tail.parse().map_err(|_| "invalid update offset")?;
            let [lo, hi] = ((limit - tail) as u16).to_le_bytes();
            let id = observed_actor.ok_or("update fixture requires actor")?;
            let actor: &mut rgb_vm::actors::Actor = &mut vm.actors_mut()[id];
            actor.update = [1, lo, hi];
            actor.update_handle = 0x8000;
            observe_links = true;
            continue;
        }
        if let Some(spec) = arg.strip_prefix("--collision=") {
            let (w, h) = spec.split_once(',').ok_or("expected map dimensions")?;
            let width: u8 = w.parse().map_err(|_| "invalid width")?;
            let height: u8 = h.parse().map_err(|_| "invalid height")?;
            let address = (limit - usize::from(width) * usize::from(height)) as u16;
            vm.world_mut().collision = rgb_vm::motion::CollisionMap {
                bank: 0,
                address,
                width,
                height,
            };
            continue;
        }
        if let Some(style) = arg.strip_prefix("--palette=") {
            observe_palette = true;
            vm.palettes_mut().style = u8::from(style == "black");
            vm.palettes_mut().speed_mask = 1;
            host.write_memory(0xff40, 0xd1);
            continue;
        }
        if arg == "--sgb" {
            observe_sgb = true;
            continue;
        }
        if let Some(script) = arg.strip_prefix("--link=") {
            let rows: Vec<Vec<u8>> = script
                .split(';')
                .map(|row| {
                    row.split(',')
                        .map(str::parse)
                        .collect::<Result<Vec<u8>, _>>()
                })
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?;
            if rows.iter().any(|r| r.len() < 2 || r.len() > 34) {
                return Err("invalid link input".into());
            }
            link_peer = Some(rows);
            continue;
        }
        if let Some(tail) = arg.strip_prefix("--projectile-tail=") {
            let tail = tail.parse::<u16>().map_err(|e| e.to_string())?;
            let addr = (limit as u16)
                .checked_sub(tail)
                .ok_or("invalid projectile tail")?
                .to_le_bytes();
            vm.scenes_mut().current = [1, addr[0], addr[1]];
            vm.projectiles_mut().sprite_count = 2;
            vm.projectiles_mut().base_tiles[..2].copy_from_slice(&[17, 73]);
            observe_projectiles = true;
            continue;
        }
        if arg == "--camera" {
            observe_camera = true;
            vm.camera_mut().settings = 63;
            vm.camera_mut().max = [128, 64];
            continue;
        }
        if let Some(samples) = arg.strip_prefix("--dialog=") {
            host.set_modal_samples(
                samples
                    .split(',')
                    .map(str::parse::<u8>)
                    .collect::<Result<Vec<u8>, _>>()
                    .map_err(|e| e.to_string())?,
            );
            host.write_memory(0xff40, 0xd1);
            vm.dialog_mut().fonts = rgb_vm::graphics::Far {
                bank: 0,
                address: limit as u16 - 3,
            };
            vm.dialog_mut().drawn = 1;
            vm.ui_mut().sound_bank = 255;
            observe_dialog = true;
            continue;
        }
        if let Some(ticks) = arg.strip_prefix("--audio=") {
            audio_ticks = Some(ticks.parse::<u8>().map_err(|e| e.to_string())?);
            continue;
        }
        if arg == "--serial" {
            observe_serial = true;
            continue;
        }
        if let Some(mode) = arg.strip_prefix("--video=") {
            observe_video = true;
            host.set_color_hardware(mode == "cgb");
            host.write_register(Register::LcdControl, 0x51);
            vm.graphics_mut().overlay_attribute = 0x83;
            vm.graphics_mut().allocated_sprite_tiles = 16;
            continue;
        }
        if let Some(dim) = arg.strip_prefix("--tilemap=") {
            let (w, h) = dim.split_once(',').ok_or("invalid map dimensions")?;
            let width: u8 = w.parse().map_err(|_| "width")?;
            let height: u8 = h.parse().map_err(|_| "height")?;
            let n = u16::from(width) * u16::from(height);
            let addr = limit as u16 - 2 * n;
            vm.camera_mut().height = height;
            let g = vm.graphics_mut();
            g.width = width;
            g.tilemap = rgb_vm::graphics::Far {
                bank: 1,
                address: addr,
            };
            g.attributes = rgb_vm::graphics::Far {
                bank: 1,
                address: addr + n,
            };
            continue;
        }
        if arg == "--scene" {
            vm.scenes_mut().current = [7, 0x34, 0x56];
            observe_scene = true;
            continue;
        }
        if arg == "--save" {
            vm.set_save_layout(rgb_vm::save::SaveLayout::new(*b"SAVE", 5325).unwrap());
            continue;
        }
        if arg == "--rtc" {
            observe_mapper = true;
            continue;
        }
        if arg == "--events" {
            observe_events = true;
            continue;
        }
        if let Some(id) = arg.strip_prefix("--actor=") {
            let id = id.parse::<usize>().map_err(|e| e.to_string())?;
            let actor = vm.actors_mut().get_mut(id).ok_or("actor out of range")?;
            for (i, range) in actor.animations.iter_mut().enumerate() {
                *range = [3 * i as u8, 3 * i as u8 + 2];
            }
            observed_actor = Some(id);
            continue;
        }
        let (index, value) = arg.split_once('=').ok_or("expected INDEX=WORD")?;
        let index = index.parse::<usize>().map_err(|e| e.to_string())?;
        let slot = vm
            .globals_mut()
            .get_mut(index)
            .ok_or("initial global out of range")?;
        *slot = value.parse::<u16>().map_err(|e| e.to_string())?;
    }
    let engine_fields = |vm: &Vm| {
        let mut fields = String::new();
        if observe_scene {
            let scene = vm.scenes();
            let bytes: Vec<u8> = scene
                .entries()
                .iter()
                .flatten()
                .copied()
                .chain(scene.current)
                .chain([scene.depth()])
                .collect();
            fields.push_str(&format!(r#","scene":{bytes:?}"#));
        }
        if observe_mapper {
            fields.push_str(&format!(r#","ram_bank":{}"#, vm.ram_bank()));
        }
        if let Some(i) = observed_actor {
            if observe_links {
                let a = &vm.actors()[i];
                let mut state = a.update_handle.to_le_bytes().to_vec();
                state.extend(a.hit_handle.to_le_bytes());
                state.extend(vm.actor_links(i));
                fields.push_str(&format!(r#","links":{state:?}"#));
            }
            fields.push_str(&format!(r#","actor":{:?}"#, vm.actors()[i].state_bytes()));
        }
        if observe_ui {
            let mut ui = vm.ui().state_bytes().to_vec();
            ui.push(vm.ui().text_direction);
            ui.extend_from_slice(&vm.ui().text);
            fields.push_str(&format!(r#","ui":{ui:?}"#));
        }
        if observe_events {
            fields.push_str(&format!(
                r#","event_slots":{:?}"#,
                vm.events().state_bytes()
            ));
        }
        fields
    };
    let mut frame = 0;
    let mut globals = *vm.globals();
    let mut changed = |state: &Vm| {
        let mut diff = Vec::new();
        for (i, (old, new)) in globals.iter_mut().zip(state.globals()).enumerate() {
            if *old != *new {
                diff.push([i, usize::from(*new)]);
                *old = *new;
            }
        }
        diff
    };
    let mut link_frame = None;
    for pass in 0..256 {
        if link_frame != Some(frame) {
            if let Some(rows) = &link_peer {
                for r in rows.iter().filter(|r| usize::from(r[0]) == frame) {
                    let l = vm.link_mut();
                    if r[1] == 1 {
                        l.sent = 1;
                    } else {
                        l.packet[..r.len() - 2].copy_from_slice(&r[2..]);
                        l.received = 1;
                    }
                }
            }
            link_frame = Some(frame);
        }
        let input = host.joypad();
        let mut escaped = false;
        let result = vm.trace_pass(&mut host, input, |vm| (changed(vm), vm.stack().to_vec(), vm.context_id(), vm.bank(), vm.lock_count(), engine_fields(vm),vm.effective_joy(input)), |(changes,before,id,entry_bank,entry_lock,engine,input), step, _| {
            if !(usize::from(origin)..limit).contains(&usize::from(step.pc)) {
                escaped = true;
                return;
            }
            let write = match step.write {
                Some((Word::Global(i), value)) => format!(r#"["globals",{i},{value}]"#),
                Some((Word::Stack(i), value)) => format!(r#"["stack",{i},{value}]"#),
                None => "null".into(),
            };
            println!(r#"{{"kind":"instruction","scheduler_pass":{pass},"logical_frame":{frame},"pc":{},"opcode":{},"joy0":{input},"stack":{before:?},"globals_changed":{changes:?},"script_bank":{},"context":{id},"lock":{entry_lock},"write":{write}{engine}}}"#,
                     step.pc - origin, step.opcode, entry_bank);
        }).map_err(|e| format!("VM error at {:#06x}: {e:?}", vm.pc()))?;
        if escaped {
            return Err("VM escaped fixture".into());
        }
        let (name, code) = match result {
            Pass::Idle => ("idle", 0),
            Pass::Busy => ("busy", 0),
            Pass::Done => ("done", 0),
            Pass::Exception { code, .. } => ("exception", code),
        };
        let mut engine = engine_fields(&vm);
        let changes = changed(&vm);
        if observe_scene {
            if let Pass::Exception {
                parameters, len, ..
            } = result
            {
                let e = vm.scenes().entries()[usize::from(parameters) / 8];
                let mut payload = vec![vm.exception_bank()];
                payload.extend_from_slice(&e[..usize::from(len)]);
                engine.push_str(&format!(r#","payload":{payload:?}"#));
            }
        }
        if observe_palette {
            let p = vm.palettes();
            let mut bytes = p.background.to_vec();
            bytes.extend(p.sprites);
            bytes.extend(p.dmg);
            bytes.extend([p.running, p.speed_mask, p.timer, p.style]);
            for addr in 0xff47..0xff4a {
                bytes.push(host.read_memory(addr).unwrap());
            }
            if host.color_hardware() {
                for b in host.color_palettes() {
                    bytes.extend(b);
                }
            }
            engine.push_str(&format!(r#","palette":{bytes:?}"#));
        }
        if observe_sgb {
            let packets: Vec<_> = host
                .events()
                .iter()
                .filter_map(|event| match event {
                    rgb_host::Event::SgbPacket(packet) => Some(packet),
                    _ => None,
                })
                .collect();
            engine.push_str(&format!(r#","sgb":{packets:?}"#));
        }
        if link_peer.is_some() {
            let l = vm.link();
            let mut bytes = vec![l.mode, l.exchange];
            bytes.extend(l.packet);
            bytes.extend([l.sent, l.received]);
            engine.push_str(&format!(r#","link_port":{bytes:?}"#));
        }
        if observe_projectiles {
            let p = vm.projectiles();
            let mut values = Vec::new();
            for d in p.definitions {
                values.extend(d);
            }
            for b in p.slots {
                for v in b.position.into_iter().chain(b.delta) {
                    values.extend(v);
                }
                values.extend([b.frame, b.start, b.end]);
                values.extend(b.definition);
                values.push(b.next);
            }
            values.extend([p.active, p.free]);
            engine.push_str(&format!(r#","projectiles":{values:?}"#));
        }
        if observe_camera {
            let c = vm.camera();
            let mut values = Vec::new();
            for v in c.position.into_iter().chain(c.clamp) {
                values.extend(v.to_le_bytes());
            }
            values.push(c.settings);
            for v in c.scroll {
                values.extend(v.to_le_bytes());
            }
            for v in c.min.into_iter().chain(c.max) {
                values.extend(v.to_le_bytes());
            }
            values.extend(c.offset.map(|v| v as u8));
            values.extend(c.pending_column);
            values.extend(c.pending_row);
            for r in c.rows {
                values.extend(r);
            }
            engine.push_str(&format!(r#","camera":{values:?}"#));
        }
        if observe_dialog {
            let d = vm.dialog();
            let mut values = vec![
                d.options,
                d.drawn,
                d.fast,
                d.font_index,
                d.font_bank,
                d.font[0],
                d.font[1],
            ];
            values.extend(d.scratch);
            engine.push_str(&format!(r#","dialog":{values:?}"#));
        }
        if audio_ticks.is_some() {
            let a = vm.audio();
            let pointer = |p: u16| {
                if p >= origin && usize::from(p) < limit {
                    p - origin
                } else {
                    p
                }
            };
            let mut v = vec![a.bank, a.mute, a.effective];
            v.extend(pointer(a.next).to_le_bytes());
            v.extend(pointer(a.current).to_le_bytes());
            v.extend([a.counter, a.pause, a.global, a.priority, a.sfx_bank]);
            v.extend(pointer(a.sample).to_le_bytes());
            v.push(a.skip);
            let t = &a.tracker;
            v.extend([
                t.muted,
                t.counter,
                t.tick_index,
                t.row_break,
                t.next_order,
                t.row,
                t.order,
                t.wave,
            ]);
            for channel in t.channel_state() {
                v.extend(channel);
            }
            for i in [0xff12, 0xff17, 0xff21, 0xff24, 0xff25] {
                v.push(host.read_memory(i).unwrap());
            }
            engine.push_str(&format!(r#","audio":{v:?}"#));
        }
        if observe_serial {
            let bytes: Vec<_> = host
                .events()
                .iter()
                .filter_map(|event| match event {
                    rgb_host::Event::SerialByte(b) => Some(*b),
                    _ => None,
                })
                .collect();
            engine.push_str(&format!(r#","serial":{bytes:?}"#));
        }
        if observe_video {
            let mut bytes = Vec::new();
            for b in 0..=u8::from(host.color_hardware()) {
                for (i, &v) in host.vram(b).unwrap().iter().enumerate() {
                    if v != 0 {
                        bytes.push([usize::from(b) * 8192 + i, usize::from(v)]);
                    }
                }
            }
            engine.push_str(&format!(r#","vram":{bytes:?}"#));
        }
        if observe_ui {
            let lcd = host.read_register(Register::LcdControl).unwrap();
            let volume = host.read_register(Register::MasterVolume).unwrap();
            engine.push_str(&format!(r#","registers":[{lcd},{volume}]"#));
        }
        println!(
            r#"{{"kind":"scheduler","scheduler_pass":{pass},"logical_frame":{frame},"result":"{name}","globals_changed":{changes:?},"exception":{code}{engine}}}"#
        );
        if matches!(result, Pass::Idle | Pass::Busy) {
            for _ in 0..audio_ticks.unwrap_or(0) {
                vm.update_audio(&mut host)
                    .map_err(|e| format!("audio update: {e:?}"))?;
            }
        }
        match result {
            Pass::Idle => {
                host.end_frame(&[]);
                frame += 1;
            }
            Pass::Busy => {}
            _ => return Ok(()),
        }
    }
    Err("fixture exceeded 256 scheduler passes".into())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
