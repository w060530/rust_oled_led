pub trait PwmOutput {
    fn set_duty_cycle(&mut self, duty_cycle: f32);

    fn enable(&mut self) {}

    fn disable(&mut self) {}
}

pub trait MotorIo {
    fn write(&mut self, high: bool);

    fn set_high(&mut self) {
        self.write(true);
    }

    fn set_low(&mut self) {
        self.write(false);
    }
}
