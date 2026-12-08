use rgb_hal::Cartridge;
use rgb_host::Host;
use rgb_vm::{Pass, Vm};

#[test]
fn two_running_scripts_exchange_bytes_on_the_link() {
    let master = [0x6c, 1, 0x6d, 3, 0, 2, 0, 0, 0];
    let slave = [0x6c, 2, 0x6d, 3, 0, 2, 0, 0, 0];
    let mut sides = [
        (Vm::new(0, 0), Host::new(&master, &[])),
        (Vm::new(0, 0), Host::new(&slave, &[])),
    ];
    for ((vm, _), word) in sides.iter_mut().zip([0x1234, 0x4567]) {
        vm.globals_mut()[..4].copy_from_slice(&[word, word, 0, 0xaa00]);
    }
    let mut done = [false; 2];
    let mut transfers = 0;
    for _ in 0..40 {
        for (i, (vm, io)) in sides.iter_mut().enumerate() {
            vm.link_mut().poll(io).unwrap();
            if !done[i] {
                done[i] = vm.run_pass(io, 0, |_, _| {}).unwrap() == Pass::Done;
            }
        }
        let mut ports = [(0, 0); 2];
        for (p, side) in ports.iter_mut().zip(&mut sides) {
            *p = (
                side.1.read_memory(0xff01).unwrap(),
                side.1.read_memory(0xff02).unwrap(),
            );
        }
        if ports[0].1 == 0x81 || ports[1].1 == 0x81 {
            assert!(ports.iter().all(|&(_, control)| control & 128 != 0));
            ports.swap(0, 1);
            for ((_, io), (incoming, _)) in sides.iter_mut().zip(ports) {
                io.write_memory(0xff01, incoming);
                io.write_memory(0xff02, 0);
            }
            transfers += 1;
        }
        if done == [true, true] {
            break;
        }
    }
    assert_eq!(done, [true, true]);
    assert_eq!(transfers, 8);
    assert_eq!(&sides[0].0.globals()[2..4], &[0x4567, 0xaa67]);
    assert_eq!(&sides[1].0.globals()[2..4], &[0x1234, 0xaa34]);
}
