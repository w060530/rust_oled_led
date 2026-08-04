use crate::component::motor::{MotorParas, PidPara};

use super::common::{clamp_velocity_output, derivative, encoder_count_to_rpm};

#[derive(Clone, Copy, Debug)]
pub struct SingleVelocityPid {
    pub v_para: PidPara,
    pub integral_limit: f32,
    pub motor_paras: MotorParas,
    pub target_rpm: f32,
    pub die_zone: f32,
    last_error: f32,
    integral: f32,
}

impl SingleVelocityPid {
    pub const fn new(motor_paras: MotorParas, v_para: PidPara, die_zone: f32) -> Self {
        Self {
            v_para,
            integral_limit: 15.0,
            motor_paras,
            target_rpm: 0.0,
            die_zone,
            last_error: 0.0,
            integral: 0.0,
        }
    }

    // `encoder_count` is the encoder count delta accumulated during `time_ms`.
    // Velocity is derived from this distance-like count, not provided directly.
    pub fn update(&mut self, encoder_count: i16, time_ms: u32) -> f32 {
        if time_ms == 0 || self.motor_paras.encoder == 0 || self.motor_paras.max_rpm == 0 {
            return 0.0;
        }

        let current_rpm = encoder_count_to_rpm(encoder_count, time_ms, self.motor_paras);
        let error = self.target_rpm - current_rpm;
        self.integral = (self.integral + error).clamp(-self.integral_limit, self.integral_limit);

        let output = self.v_para.kp * error
            + self.v_para.ki * self.integral
            - self.v_para.kd * derivative(error, self.last_error, time_ms);

        self.last_error = error;

        clamp_velocity_output(output, self.motor_paras)
    }

    pub fn reset(&mut self) {
        self.target_rpm = 0.0;
        self.last_error = 0.0;
        self.integral = 0.0;
    }
}
