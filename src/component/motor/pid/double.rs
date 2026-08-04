use crate::component::motor::{MotorParas, PidPara};

#[derive(Clone, Copy, Debug)]
pub struct DoublePid {
    pub c_para: PidPara,
    pub v_para: PidPara,
    pub integral_limit: i32,
    pub v_integral_limit: f32,
    pub motor_paras: MotorParas,
    pub target: i32,
    pub die_zone: f32,
    v_target: f32,
    c_last_error: i32,
    c_integral: i32,
    v_last_error: f32,
    v_integral: f32,
}

impl DoublePid {
    pub const fn new(
        motor_paras: MotorParas,
        c_para: PidPara,
        v_para: PidPara,
        die_zone: f32,
    ) -> Self {
        Self {
            c_para,
            v_para,
            integral_limit: 15,
            v_integral_limit: 15.0,
            motor_paras,
            target: 0,
            die_zone,
            v_target: 0.0,
            c_last_error: 0,
            c_integral: 0,
            v_last_error: 0.0,
            v_integral: 0.0,
        }
    }

    pub fn update(&mut self, encoder_count: i16, time_ms: u32) -> f32 {
        if time_ms == 0 {
            return 0.0;
        }

        self.target -= encoder_count as i32;
        self.c_integral = (self.c_integral + self.target)
            .clamp(-self.integral_limit, self.integral_limit);

        let time = time_ms as f32;
        let position_output = (self.c_para.kp * self.target as f32
            + self.c_para.ki * self.c_integral as f32
            - self.c_para.kd * ((self.target - self.c_last_error) as f32 / time))
            / time;

        let mut velocity_target = position_output
            / self.motor_paras.max_rpm as f32
            / 60.0
            * 1000.0
            / 5.0;

        self.c_last_error = self.target;

        let velocity_limit = self.motor_paras.max_rpm as f32 / 60.0 * 1000.0 / 330.0;
        velocity_target = velocity_target.clamp(-velocity_limit, velocity_limit);

        let velocity_now = encoder_count as f32 / time;
        self.v_target = velocity_target - velocity_now;
        self.v_integral = (self.v_integral + self.v_target)
            .clamp(-self.v_integral_limit, self.v_integral_limit);

        let output = self.v_para.kp * self.v_target
            + self.v_para.ki * self.v_integral
            - self.v_para.kd * ((self.v_target - self.v_last_error) / time);

        self.v_last_error = self.v_target;

        output
    }

    pub fn reset(&mut self) {
        self.target = 0;
        self.c_last_error = 0;
        self.c_integral = 0;
        self.v_target = 0.0;
        self.v_last_error = 0.0;
        self.v_integral = 0.0;
    }
}
