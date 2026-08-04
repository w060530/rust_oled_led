use embassy_executor::Spawner;
use embassy_stm32::gpio::{Level, Output};
use embassy_stm32::usart::Uart;
use embassy_time::Timer;
use {defmt_rtt as _, panic_probe as _};


pub trait IOPort {
    fn set_level(&mut self, level: Level);
}

impl<'d> IOPort for Output<'d> {
    #[inline]
    fn set_level(&mut self, level: Level) {
        self.set_level(level);
    }
}

pub struct StepMotorIO<T: IOPort> {
    enable: Option<T>,
    direction: T,
    step: T,
}

impl<T: IOPort> StepMotorIO<T> {
    pub fn new(mut enable: Option<T>, mut direction: T, mut step: T) -> Self {
        if let Some(e) = enable.as_mut() {
            e.set_level(Level::Low);
        }
        direction.set_level(Level::Low);
        step.set_level(Level::Low);
        Self {
            enable,
            direction,
            step,
        }
    }

    pub async fn step_once(&mut self, delay: u32) {
        self.step.set_level(Level::High);
        Timer::after_millis(delay as u64).await;
        self.step.set_level(Level::Low);
    }

    pub async fn steps(&mut self, steps: u32, delay: u32) {
        for _i in 0..steps {
            self.step_once(delay / 2).await;
            Timer::after_millis((delay / 2) as u64).await;
        }
    }

    pub fn set_enabled(&mut self, enabled: bool){
        if let Some(e) = self.enable.as_mut() {
            e.set_level(if enabled { Level::Low } else { Level::High });
        }
    }

    pub fn set_direction(&mut self, dir : bool){
        self.direction.set_level(if dir { Level::High } else { Level::Low });
    }
}

