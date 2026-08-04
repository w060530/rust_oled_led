use crate::component::motor::{
    DoublePid, MotorBridge, MotorDirection, MotorIo, PwmOutput, SinglePositionPid, TriplePid,
};

pub struct EncodeMotor<PWM, IO, E>
where
    PWM: PwmOutput,
    IO: MotorIo,
{
    single_position_pid: SinglePositionPid,
    double_pid: DoublePid,
    triple_pid: TriplePid,
    pwm_channel: PWM,
    bridge: MotorBridge<IO>,
    _encoder: E,
    state: MotorDirection,
    max_speed: f32,
}

impl<PWM, IO, E> EncodeMotor<PWM, IO, E>
where
    PWM: PwmOutput,
    IO: MotorIo,
{
    pub fn new(
        single_position_pid: SinglePositionPid,
        double_pid: DoublePid,
        triple_pid: TriplePid,
        pwm_channel: PWM,
        bridge: MotorBridge<IO>,
        encoder: E,
    ) -> Self {
        Self {
            single_position_pid,
            double_pid,
            triple_pid,
            pwm_channel,
            bridge,
            _encoder: encoder,
            state: MotorDirection::Lock,
            max_speed: 1.0,
        }
    }

    pub fn update_single_position(&mut self, time_ms: u32, encoder_count: i16) -> f32 {
        let mut duty = self.single_position_pid.update(encoder_count, time_ms);
        let die_zone = self.single_position_pid.die_zone;

        self.apply_direction(&mut duty);

        if duty <= die_zone {
            duty = 0.0;
            self.single_position_pid.reset();
            self.state = MotorDirection::Lock;
        }

        duty
    }

    pub fn update_double(&mut self, time_ms: u32, encoder_count: i16) -> f32 {
        let mut duty = self.double_pid.update(encoder_count, time_ms);
        let die_zone = self.double_pid.die_zone;

        self.apply_direction(&mut duty);

        if duty <= die_zone {
            duty = 0.0;
            self.double_pid.reset();
            self.state = MotorDirection::Lock;
        }

        duty
    }

    pub fn update_triple(&mut self, time_ms: u32, encoder_count: u16, duty_cycle: f32) -> f32 {
        let mut duty = self.triple_pid.update(encoder_count, duty_cycle, time_ms);
        let die_zone = self.triple_pid.die_zone;

        self.apply_direction(&mut duty);

        if duty <= die_zone {
            duty = 0.0;
            self.triple_pid.reset();
            self.state = MotorDirection::Lock;
        }

        duty
    }

    pub fn set_direction(&mut self, dir: bool) {
        self.bridge.set_direction(dir);
    }

    pub fn set_max_speed(&mut self, speed: f32) {
        self.max_speed = speed.clamp(0.0, 1.0);
    }

    pub fn set_speed(&mut self, speed: f32) {
        self.pwm_channel.set_duty_cycle(speed.clamp(0.0, self.max_speed));
    }

    fn apply_direction(&mut self, duty: &mut f32) {
        if *duty > 0.0 {
            self.set_direction(true);
            self.state = MotorDirection::Ahead;
        } else {
            *duty = -*duty;
            self.set_direction(false);
            self.state = MotorDirection::Back;
        }
    }
}
