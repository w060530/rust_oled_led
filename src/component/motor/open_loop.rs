use crate::component::motor::{MotorBridge, PwmOutput};

pub struct OpenLoopMotor<PWM, IO, E>
where
    PWM: PwmOutput,
    IO: crate::component::motor::MotorIo,
{
    pwm_channel: PWM,
    bridge: MotorBridge<IO>,
    _encoder: E,
    max_speed: f32,
}

impl<PWM, IO, E> OpenLoopMotor<PWM, IO, E>
where
    PWM: PwmOutput,
    IO: crate::component::motor::MotorIo,
{
    pub fn new(pwm_channel: PWM, bridge: MotorBridge<IO>, encoder: E) -> Self {
        Self {
            pwm_channel,
            bridge,
            _encoder: encoder,
            max_speed: 1.0,
        }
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
}

pub type NullMotor<PWM, IO, E> = OpenLoopMotor<PWM, IO, E>;
