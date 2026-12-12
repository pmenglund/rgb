//! The GBVM cooperative scheduler uses a FIFO active list and a LIFO free list.
use super::{
    Cartridge, Error, Outcome, Pass, Step, Stream, Vm, Word, GLOBAL_WORDS, INSTRUCTIONS_PER_PASS,
    STACK_WORDS,
};

pub const CONTEXTS: usize = 16;

#[derive(Clone, Copy)]
pub(super) enum Handle {
    Word(u16),
    Actor(u8),
    Input(u8),
    Timer(u8),
    Music(u8),
}
#[derive(Clone, Copy)]
struct Context {
    pc: u16,
    bank: u8,
    depth: u8,
    locks: u8,
    next: u8,
    handle: Option<Handle>,
    terminated: bool,
    flags: u8,
    #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
    native_fresh: bool,
}

impl Context {
    const EMPTY: Self = Self {
        pc: 0,
        bank: 0,
        depth: 0,
        locks: 0,
        next: 0,
        handle: None,
        terminated: false,
        flags: 0,
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        native_fresh: true,
    };
}

pub(super) struct Threads {
    contexts: [Context; CONTEXTS],
    pub(super) current: u8,
    first: u8,
    tail: u8,
    free: u8,
    pub(super) locks: u8,
}

impl Threads {
    pub(super) const fn new(pc: u16, bank: u8) -> Self {
        let mut contexts = [Context::EMPTY; CONTEXTS];
        contexts[0].pc = pc;
        contexts[0].bank = bank;
        let mut i = 1;
        while i + 1 < CONTEXTS {
            contexts[i].next = i as u8 + 2;
            i += 1;
        }
        Self {
            contexts,
            current: 1,
            first: 1,
            tail: 1,
            free: 2,
            locks: 0,
        }
    }
}

impl Vm {
    pub(super) fn thread_flags(&self) -> u8 {
        self.threads.contexts[usize::from(self.context_id() - 1)].flags
    }
    pub(super) fn set_thread_flags(&mut self, flags: u8) {
        self.threads.contexts[usize::from(self.context_id() - 1)].flags = flags;
    }

    pub fn context_id(&self) -> u8 {
        self.threads.current
    }

    pub(super) fn stack_base(&self) -> usize {
        GLOBAL_WORDS + (CONTEXTS - usize::from(self.threads.current)) * STACK_WORDS
    }

    pub(super) fn absolute_index(&self, word: Word) -> u16 {
        match word {
            Word::Global(i) => i,
            Word::Stack(i) => self.stack_base() as u16 + u16::from(i),
        }
    }

    pub(super) fn absolute_mut(&mut self, index: u16) -> &mut u16 {
        let index = usize::from(index);
        if index < GLOBAL_WORDS {
            return &mut self.globals[index];
        }
        let offset = index - GLOBAL_WORDS;
        if offset / STACK_WORDS == CONTEXTS - 1 {
            &mut self.stack[offset % STACK_WORDS]
        } else {
            &mut self.other_stacks[offset / STACK_WORDS][offset % STACK_WORDS]
        }
    }

    pub(super) fn store_word(&mut self, slot: Word, value: u16) {
        let idx = self.absolute_index(slot);
        super::commit_word(self.absolute_mut(idx), value);
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.dispatch"
    )]
    #[cfg_attr(all(feature = "native-sm83", target_arch = "sm83"), inline(never))]
    pub(super) fn begin_thread<const N: usize>(
        &mut self,
        stream: &mut Stream<'_, impl Cartridge>,
        count: u8,
    ) -> Result<(), Error> {
        let handle = self.variable(stream.word()? as i16)?;
        let handle = self.absolute_index(handle);
        let pc = stream.word()?;
        let bank = stream.byte()?;
        let id = self.threads.free;
        if id == 0 {
            return Ok(());
        }
        if usize::from(count) > N {
            return Err(Error::StackOverflow);
        }
        // Script variables can alias any stack. Read all arguments before
        // changing the handle or writing the child stack.
        let mut args = [0; N];
        for arg in &mut args[..usize::from(count)] {
            let source = self.variable(stream.word()?.swap_bytes() as i16)?;
            *arg = if self.absolute_index(source) == handle {
                u16::from(id)
            } else {
                self.read_word(source)
            };
        }
        self.spawn_context(pc, bank, Handle::Word(handle), &args[..usize::from(count)]);
        Ok(())
    }

    pub(super) fn spawn_context(&mut self, pc: u16, bank: u8, handle: Handle, args: &[u16]) {
        if self.threads.free == 0 {
            return;
        }
        let id = self.threads.free;
        let slot = usize::from(id - 1);
        self.threads.free = self.threads.contexts[slot].next;
        self.threads.contexts[slot] = Context {
            pc,
            bank,
            depth: args.len() as u8,
            handle: Some(handle),
            ..Context::EMPTY
        };
        if self.threads.tail == 0 {
            self.threads.first = id;
            self.threads.current = id;
            self.finished = false;
            self.bank = bank;
            self.pc = pc;
            self.depth = args.len() as u8;
            self.lock_count = 0;
        } else {
            self.threads.contexts[usize::from(self.threads.tail - 1)].next = id;
        }
        self.threads.tail = id;
        self.set_handle(handle, u16::from(id));
        self.stack_for_mut(id)[..args.len()].copy_from_slice(args);
    }

    pub(super) fn handle_value(&self, h: Handle) -> u16 {
        match h {
            Handle::Word(i) => self.read_word(Word::Global(i)),
            Handle::Actor(i) => self.actors[usize::from(i)].update_handle,
            Handle::Input(i) => self.events.inputs[usize::from(i)].handle,
            Handle::Timer(i) => self.events.timers[usize::from(i)].handle,
            Handle::Music(i) => self.events.music[usize::from(i)].handle,
        }
    }
    fn set_handle(&mut self, h: Handle, v: u16) {
        match h {
            Handle::Word(i) => *self.absolute_mut(i) = v,
            Handle::Actor(i) => self.actors[usize::from(i)].update_handle = v,
            Handle::Input(i) => self.events.inputs[usize::from(i)].handle = v,
            Handle::Timer(i) => self.events.timers[usize::from(i)].handle = v,
            Handle::Music(i) => self.events.music[usize::from(i)].handle = v,
        }
    }
    #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
    pub(super) fn handle_address(&mut self, h: Handle) -> u16 {
        use core::ptr::addr_of_mut;
        let address = match h {
            Handle::Word(i) => self.absolute_mut(i) as *mut u16,
            Handle::Actor(i) => addr_of_mut!(self.actors[usize::from(i)].update_handle),
            Handle::Input(i) => addr_of_mut!(self.events.inputs[usize::from(i)].handle),
            Handle::Timer(i) => addr_of_mut!(self.events.timers[usize::from(i)].handle),
            Handle::Music(i) => addr_of_mut!(self.events.music[usize::from(i)].handle),
        };
        address as u16
    }
    pub(super) fn detach_thread(&mut self, id: u8) {
        let mut c = self.threads.first;
        while c != 0 {
            let ctx = &mut self.threads.contexts[usize::from(c - 1)];
            if c == id {
                ctx.handle = None;
                break;
            }
            c = ctx.next;
        }
    }
    pub(super) fn finish_script_handles(&mut self) {
        let mut id = self.threads.first;
        while id != 0 {
            let ctx = self.threads.contexts[usize::from(id - 1)];
            if let Some(handle) = ctx.handle {
                self.set_handle(handle, self.handle_value(handle) | 0x8000);
            }
            id = ctx.next;
        }
    }

    pub(super) fn terminate_thread(&mut self, id: u8) {
        let mut cursor = self.threads.first;
        while cursor != 0 {
            let ctx = &mut self.threads.contexts[usize::from(cursor - 1)];
            if cursor == id {
                ctx.terminated = true;
                if let Some(handle) = ctx.handle.take() {
                    let val = self.handle_value(handle);
                    self.set_handle(handle, val | 0x8000);
                }
                break;
            }
            cursor = ctx.next;
        }
    }

    #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
    pub(super) fn take_native_fresh(&mut self) -> bool {
        core::mem::take(
            &mut self.threads.contexts[usize::from(self.threads.current - 1)].native_fresh,
        )
    }

    #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
    pub(super) fn native_links(&self) -> (u8, Option<Handle>) {
        let ctx = &self.threads.contexts[usize::from(self.context_id() - 1)];
        (ctx.next, ctx.handle)
    }

    fn switch_context(&mut self, id: u8) {
        if self.threads.current == id {
            return;
        }
        let old = &mut self.threads.contexts[usize::from(self.threads.current - 1)];
        old.pc = self.pc;
        old.bank = self.bank;
        old.depth = self.depth;
        old.locks = self.lock_count;
        self.threads.current = id;
        let new = &self.threads.contexts[usize::from(id - 1)];
        self.pc = new.pc;
        self.bank = new.bank;
        self.depth = new.depth;
        self.lock_count = new.locks;
        self.finished = false;
    }

    fn remove_current(&mut self, previous: u8, next: u8) {
        let id = self.threads.current;
        let ctx = &mut self.threads.contexts[usize::from(id - 1)];
        ctx.next = self.threads.free;
        self.threads.free = id;
        let handle = ctx.handle.take();
        if let Some(handle) = handle {
            let val = self.handle_value(handle);
            self.set_handle(handle, val | 0x8000);
        }
        if previous == 0 {
            self.threads.first = next;
        } else {
            self.threads.contexts[usize::from(previous - 1)].next = next;
        }
        if next == 0 {
            self.threads.tail = previous;
        }
        self.threads.locks = self.threads.locks.wrapping_sub(self.lock_count);
        self.lock_count = 0;
    }

    pub(super) fn schedule(
        &mut self,
        mut execute: impl FnMut(&mut Self) -> Result<Step, Error>,
        observe: &mut impl FnMut(Step, &Self),
    ) -> Result<Pass, Error> {
        let mut id = self.threads.first;
        let mut previous = 0;
        if self.threads.locks != 0 {
            while id != self.threads.current {
                previous = id;
                id = self.threads.contexts[usize::from(id - 1)].next;
            }
        }
        let mut all_idle = true;
        let mut left = INSTRUCTIONS_PER_PASS;
        while id != 0 {
            self.switch_context(id);
            let outcome = if self.finished || self.threads.contexts[usize::from(id - 1)].terminated
            {
                Outcome::Done
            } else {
                let step = execute(self)?;
                observe(step, self);
                step.outcome
            };
            let next = self.threads.contexts[usize::from(id - 1)].next;
            match outcome {
                Outcome::Done => self.remove_current(previous, next),
                Outcome::Exception {
                    code,
                    parameters,
                    len,
                } => {
                    return Ok(Pass::Exception {
                        code,
                        parameters,
                        len,
                    })
                }
                _ => {
                    if outcome == Outcome::Continue {
                        left -= 1;
                        if left != 0 {
                            continue;
                        }
                    }
                    if self.threads.locks != 0 {
                        break;
                    }
                    all_idle &= outcome == Outcome::Idle;
                    previous = id;
                    left = INSTRUCTIONS_PER_PASS;
                }
            }
            id = next;
        }
        Ok(if self.threads.first == 0 {
            self.finished = true;
            Pass::Done
        } else if all_idle {
            Pass::Idle
        } else {
            Pass::Busy
        })
    }
}
