use crate::{bus::MAX_INSTRUCTION_CYCLES, Fault, Machine, Registers, Step};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum StopReason {
    Cancelled,
    NoCompletedFrame,
    Stopped,
    Fault(Fault),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct AdvanceError {
    pub reason: StopReason,
    pub cycle: u64,
    pub elapsed: u64,
    pub last_frame: Option<u64>,
}

/// At a boundary inside an instruction, registers describe the last retired
/// instruction. Bus transfers up to the boundary have already taken effect.
#[derive(Clone, Copy)]
pub(crate) struct InFlight {
    regs: Registers,
    enable_pending: bool,
    halted: bool,
    halt_bug: bool,
    pending: u8,
    stopped: bool,
    fault: Option<Fault>,
}

impl Machine {
    pub fn frames(&self) -> u64 {
        self.bus.lcd.frames
    }
    pub fn display_enabled(&self) -> bool {
        self.bus.lcd.enabled()
    }
    pub fn last_frame(&self) -> Option<u64> {
        (self.frames() != 0).then_some(self.frames())
    }
    pub fn pixels(&self) -> Option<&[u8]> {
        self.last_frame().map(|_| self.bus.lcd.pixels.as_ref())
    }
    pub fn vblank_interrupts(&self) -> u64 {
        self.bus.lcd.interrupts
    }
    pub fn last_vblank_interrupt_line(&self) -> Option<u8> {
        self.bus.lcd.last_irq_line
    }

    pub fn step(&mut self) -> Result<Step, Fault> {
        loop {
            let result = self.step_bounded(MAX_INSTRUCTION_CYCLES);
            if self.in_flight.is_none() || result.is_err() {
                return result;
            }
        }
    }

    #[inline]
    fn step_bounded(&mut self, budget: u64) -> Result<Step, Fault> {
        if self.bus.stall() {
            return Ok(Step::Stalled);
        }
        // HALT consumes exactly one cycle until an enabled interrupt arrives.
        // Stalls still take priority, and a split interrupt must replay first.
        if self.halted && self.in_flight.is_none() && self.bus.pending() == 0 {
            self.bus.halt_tick();
            return Ok(Step::Halted);
        }
        // A block can begin between two transfers of the same instruction.
        // Suspend at that edge and resume only after the DMA stall.
        let budget = budget.min(
            self.bus
                .lcd
                .until_hblank_dma()
                .max(self.bus.dots_per_cycle()),
        );
        if self.in_flight.is_none() && budget >= MAX_INSTRUCTION_CYCLES {
            return self.execute_step(self.bus.pending());
        }
        self.split_step(budget)
    }

    // Most instructions fit. Keep transfer recording and register restoration
    // off the path taken between timing boundaries.
    #[inline(never)]
    fn split_step(&mut self, budget: u64) -> Result<Step, Fault> {
        let initial = self.in_flight.take().unwrap_or(InFlight {
            regs: self.regs,
            enable_pending: self.enable_pending,
            halted: self.halted,
            halt_bug: self.halt_bug,
            pending: self.bus.pending(),
            stopped: self.stopped,
            fault: self.fault,
        });
        self.bus.begin_instruction(budget);
        let outcome = self.execute_step(initial.pending);
        if !self.bus.finish_instruction() {
            self.stopped = initial.stopped;
            self.fault = initial.fault;
            self.in_flight = Some(initial);
            self.regs = initial.regs;
            self.enable_pending = initial.enable_pending;
            self.halted = initial.halted;
            self.halt_bug = initial.halt_bug;
        }
        outcome
    }

    /// Stop at VBlank exit, a cancellation point, or the last whole machine
    /// cycle within the caller's T-cycle budget. No rollback of elapsed time.
    pub fn advance(
        &mut self,
        buttons: u8,
        budget: u64,
        mut cancelled: impl FnMut() -> bool,
    ) -> Result<u64, AdvanceError> {
        let start = self.cycles();
        let frame = self.frames();
        let reason = loop {
            if cancelled() {
                break StopReason::Cancelled;
            }
            let left = budget - (self.cycles() - start);
            if left < self.bus.dots_per_cycle() {
                break StopReason::NoCompletedFrame;
            }
            if self.cycles() == start {
                self.set_buttons(buttons);
            }
            let limit = left
                .min(self.bus.lcd.remaining().max(self.bus.dots_per_cycle()))
                .min(MAX_INSTRUCTION_CYCLES);
            match self.step_bounded(limit) {
                Err(fault) => break StopReason::Fault(fault),
                Ok(Step::Stopped) => break StopReason::Stopped,
                Ok(_) if self.frames() != frame => return Ok(self.frames()),
                Ok(_) => {}
            }
        };
        Err(AdvanceError {
            reason,
            cycle: self.cycles(),
            elapsed: self.cycles() - start,
            last_frame: self.last_frame(),
        })
    }
}
