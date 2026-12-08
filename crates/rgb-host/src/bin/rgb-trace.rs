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
        if let Some(i) = observed_actor {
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
    let mut engine = engine_fields(&vm);
    let mut entry_lock = vm.lock_count();
    let mut entry_bank = vm.bank();
    let mut frame = 0;
    let mut globals = *vm.globals();
    let mut changes: Vec<[usize; 2]> = Vec::new();
    let mut before = Vec::<u16>::new();
    for pass in 0..256 {
        let input = host.joypad();
        let mut escaped = false;
        let result = vm.run_pass(&mut host, input, |step, vm| {
            if !(usize::from(origin)..limit).contains(&usize::from(step.pc)) {
                escaped = true;
                return;
            }
            let write = match step.write {
                Some((Word::Global(i), value)) => format!(r#"["globals",{i},{value}]"#),
                Some((Word::Stack(i), value)) => format!(r#"["stack",{i},{value}]"#),
                None => "null".into(),
            };
            println!(r#"{{"kind":"instruction","scheduler_pass":{pass},"logical_frame":{frame},"pc":{},"opcode":{},"joy0":{input},"stack":{before:?},"globals_changed":{changes:?},"script_bank":{},"context":1,"lock":{entry_lock},"write":{write}{engine}}}"#,
                     step.pc - origin, step.opcode, entry_bank);
            engine = engine_fields(vm);
            entry_lock = vm.lock_count();
            entry_bank = vm.bank();
            changes.clear();
            for (index, (old, new)) in globals.iter_mut().zip(vm.globals()).enumerate() {
                if *old != *new {
                    changes.push([index, usize::from(*new)]);
                    *old = *new;
                }
            }
            before.clear();
            before.extend_from_slice(vm.stack());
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
        if observe_ui {
            let lcd = host.read_register(Register::LcdControl).unwrap();
            let volume = host.read_register(Register::MasterVolume).unwrap();
            engine.push_str(&format!(r#","registers":[{lcd},{volume}]"#));
        }
        println!(
            r#"{{"kind":"scheduler","scheduler_pass":{pass},"logical_frame":{frame},"result":"{name}","globals_changed":{changes:?},"exception":{code}{engine}}}"#
        );
        engine = engine_fields(&vm);
        changes.clear();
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
