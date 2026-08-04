use crate::component::motor::{MotorParas, PidPara};

pub(crate) fn clamp_velocity_output(output: f32, motor_paras: MotorParas) -> f32 {
    (output / motor_paras.max_rpm as f32).clamp(-1.0, 1.0)
}

pub(crate) fn encoder_count_to_rpm(encoder_count: i16, time_ms: u32, motor_paras: MotorParas) -> f32 {
    encoder_count as f32 * 60_000.0 / motor_paras.encoder as f32 / time_ms as f32
}

pub(crate) fn derivative(error: f32, last_error: f32, time_ms: u32) -> f32 {
    (error - last_error) / time_ms as f32
}

pub(crate) fn _keep_imports(_: MotorParas, _: PidPara) {}
