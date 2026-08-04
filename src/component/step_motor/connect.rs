use core::ops::{Index, IndexMut};

pub(crate) struct Command {
    pub data: [u8; 16],
    pub size: usize,
}

impl Command {
    pub(crate) fn new() -> Self {
        Self {
            data: [0; 16],
            size: 0,
        }
    }
}

impl Index<usize> for Command {
    type Output = u8;
    #[inline]
    fn index(&self, index: usize) -> &Self::Output {
        &self.data[index]
    }
}

impl IndexMut<usize> for Command {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.data[index]
    }
}

pub(crate) trait StepCommandTrait {
    fn reset_zero_point(&self) -> Command;
    fn set_enable(&self, enabled: bool) -> Command;
    fn set_velocity(&self, velocity: u16, dir: bool, acc: u16, sync: bool) -> Command;
    fn set_position(&self, position: u32, dir: bool, acc: u16, velocity: u16, sync: bool) -> Command;
    fn stop_now(&self) -> Command;
    fn run_sync_task(addr: u8) -> Command;
    fn set_sub_division(&self, sub_division: u8) -> Command;
    fn calibrate(&self) -> Command;
    fn clear(&self) -> Command;
}

pub(crate) trait AddressedStepCommand: StepCommandTrait {
    fn address(&self) -> u8;
}
