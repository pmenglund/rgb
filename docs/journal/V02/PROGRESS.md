# V02 · Run the Rust interpreter inside a cartridge

T02 exercised hardware registers directly. V02 will run the same game bytecode through the pinned C interpreter and the Rust interpreter on emulated SM83 CPUs. The first comparison covers the stack, variable writes, input across a wait, stopping and raising an exception. This is a test of the running cartridge with fixed memory. [Implementation plan](plan.md)
