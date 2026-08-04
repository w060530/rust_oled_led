use crate::component::motor::{MotorParas, PidPara};

#[derive(Clone, Copy, Debug)]
pub struct TriplePid {
    pub motor_paras: MotorParas,
    pub c_para: PidPara,
    pub t_para: PidPara,
    pub s_para: PidPara,
    pub die_zone: f32,
    t_error: f32,
    t_last_error: f32,
    t_integral: f32,
    c_error: u16,
    c_last_error: u16,
    c_integral: u16,
    s_error: f32,
    s_last_error: f32,
    s_integral: f32,
    s_integral_limit: f32,
    c_integral_limit: u16,
    t_integral_limit: f32,
}

impl TriplePid {
    pub const fn new(
        motor_paras: MotorParas,
        c_para: PidPara,
        t_para: PidPara,
        s_para: PidPara,
        die_zone: f32,
    ) -> Self {
        Self {
            motor_paras,
            c_para,
            t_para,
            s_para,
            die_zone,
            t_error: 0.0,
            t_last_error: 0.0,
            t_integral: 0.0,
            c_error: 0,
            c_last_error: 0,
            c_integral: 0,
            s_error: 0.0,
            s_last_error: 0.0,
            s_integral: 0.0,
            s_integral_limit: 100.0,
            c_integral_limit: 100,
            t_integral_limit: 100.0,
        }
    }

    pub fn update(&mut self, encoder_count: u16, duty_cycle: f32, time_ms: u32) -> f32 {
        if time_ms == 0 {
            return 0.0;
        }

        self.c_error = self.c_error.saturating_sub(encoder_count);
        self.c_last_error = self.c_error;
        self.c_integral = self.c_integral.wrapping_add(self.c_error) % self.c_integral_limit;

        let temp = self.c_para.kp * self.c_error as f32
            + self.c_para.ki * self.c_integral as f32
            - self.c_para.kd * (self.c_error.saturating_sub(self.c_last_error)) as f32;

        let time = time_ms as f32;
        self.t_error = temp - duty_cycle;
        self.t_last_error = self.t_error;
        self.t_integral += self.t_error;
        self.t_integral += 250.0 * 60.0 / time / 1000.0;
        if self.t_integral > self.t_integral_limit {
            self.t_integral = self.t_integral_limit;
        }

        let current_speed = encoder_count as f32 / time;
        let normalized_speed =
            (current_speed + current_speed) / (2.0 * self.motor_paras.max_rpm as f32);
        self.s_error = temp - normalized_speed;
        self.s_last_error = self.s_error;
        self.s_integral += self.s_error;
        self.s_integral += 250.0 * 60.0 / time / 1000.0;
        if self.s_integral > self.s_integral_limit {
            self.s_integral = self.s_integral_limit;
        }

        self.t_para.kp * self.t_error
            + self.t_para.ki * self.t_integral
            - self.t_para.kd * (self.t_error - self.t_last_error)
    }

    pub fn reset(&mut self) {
        self.t_error = 0.0;
        self.t_last_error = 0.0;
        self.t_integral = 0.0;
        self.c_error = 0;
        self.c_last_error = 0;
        self.c_integral = 0;
        self.s_error = 0.0;
        self.s_last_error = 0.0;
        self.s_integral = 0.0;
    }
}
