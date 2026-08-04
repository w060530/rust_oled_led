#[derive(Clone, Copy, Debug)]
pub struct MotorParas {
    pub max_rpm: u32,
    pub encoder: u32,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MotorDirection {
    Back = 0,
    Ahead = 1,
    Lock = 2,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PidPara {
    pub kp: f32,
    pub ki: f32,
    pub kd: f32,
}
