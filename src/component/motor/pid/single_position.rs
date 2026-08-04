use crate::component::motor::{MotorParas, PidPara};

#[derive(Clone, Copy, Debug)]
pub struct SinglePositionPid {
    pub c_para: PidPara,
    pub integral_limit: i16,
    pub motor_paras: MotorParas,
    pub target: i16,
    pub die_zone: f32,
    last_error: i16,
    integral: i16,
}

impl SinglePositionPid {
    pub const fn new(motor_paras: MotorParas, c_para: PidPara, die_zone: f32) -> Self {
        Self {
            c_para,
            integral_limit: 15,
            motor_paras,
            target: 0,
            die_zone,
            last_error: 0,
            integral: 0,
        }
    }

    pub fn update(&mut self, encoder_count: i16, time_ms: u32) -> f32 {
        if time_ms == 0 {
            return 0.0;
        }

        self.target -= encoder_count;
        self.integral = (self.integral + self.target)
            .clamp(-self.integral_limit, self.integral_limit);

        let target = self.target as f32;
        let integral = self.integral as f32;
        let derivative = (self.target - self.last_error) as f32;

        let mut output = self.c_para.kp * target
            + self.c_para.ki * integral
            - self.c_para.kd * derivative;

        output = output / self.motor_paras.max_rpm as f32 / 60.0 / time_ms as f32 * 1000.0;
        self.last_error = self.target;

        output
    }

    pub fn reset(&mut self) {
        self.last_error = 0;
        self.integral = 0;
        self.target = 0;
    }
}
