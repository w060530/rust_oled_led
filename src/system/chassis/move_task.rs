//! 运动任务定义与几何计算
//!
//! 根据轮径、轮距、细分等机械参数，
//! 将"方向+距离"转换为每台电机的脉冲数/速度/加速度。

const PI: f32 = core::f32::consts::PI;

/// 底盘运动方向
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoveDirection {
    Forward,
    Backward,
    Left,
    Right,
    RotateLeft,
    RotateRight,
    LeftForward,
    RightForward,
    LeftBackward,
    RightBackward,
}

/// 单次运动的电机参数
#[derive(Clone, Copy, Debug)]
pub struct MoveInfo {
    pub acceleration: u8,
    pub velocity: u16,
    pub distance: u32,
}

/// 底盘机械几何参数
#[derive(Clone, Copy, Debug)]
pub struct MotionGeometry {
    /// 轮半径（mm）
    pub radius: f32,
    /// 中心到轮子的距离（mm）
    pub motor_distance: f32,
    /// 细分值
    pub sub_division: u8,
    /// 步进角度：true=1.8°（200脉冲/圈），false=0.9°（400脉冲/圈）
    pub is_18_angle: bool,
    /// 旋转修正系数
    pub rotate_fix_factor: f32,
}

impl MotionGeometry {
    pub const fn new(radius: f32, motor_distance: f32, sub_division: u8, is_18_angle: bool) -> Self {
        Self {
            radius,
            motor_distance,
            sub_division,
            is_18_angle,
            rotate_fix_factor: 1.414_213_5,
        }
    }

    /// 根据移动距离和修正系数计算运动参数
    pub fn get_move_info(&self, distance_mill: f32, factor: f32) -> MoveInfo {
        let circles = distance_mill / self.radius / 2.0 / PI;
        let pulses_per_circle = (self.pulses_per_circle() * factor) as u32;
        let pulses = (pulses_per_circle as f32 * circles) as u32;

        let mut acceleration = (pulses / 10).saturating_mul(60) / pulses_per_circle.max(1);
        acceleration = acceleration.clamp(5, 10);

        let mut velocity = (pulses / 5).saturating_mul(60) / pulses_per_circle.max(1);
        velocity = velocity.clamp(10, 45);

        MoveInfo {
            acceleration: acceleration as u8,
            velocity: velocity as u16,
            distance: pulses,
        }
    }

    /// 根据方向计算运动参数
    pub fn get_move_info_by_direction(&self, direction: MoveDirection, distance_mill: f32) -> MoveInfo {
        let factor = if matches!(direction, MoveDirection::RotateLeft | MoveDirection::RotateRight) {
            self.rotate_fix_factor
        } else {
            1.0
        };

        let travel_distance = if matches!(direction, MoveDirection::RotateLeft | MoveDirection::RotateRight) {
            distance_mill.abs() / 360.0 * 2.0 * PI * self.motor_distance
        } else {
            distance_mill.abs()
        };

        self.get_move_info(travel_distance, factor)
    }

    fn pulses_to_cycles(&self, pulses: u32) -> f32 {
        pulses as f32 / self.pulses_per_circle()
    }

    fn pulses_per_circle(&self) -> f32 {
        let base = if self.is_18_angle { 200.0 } else { 400.0 };
        base * self.sub_division.max(1) as f32
    }
}

/// 运动耗时估算
#[derive(Clone, Copy, Debug)]
pub struct MoveDuration {
    pub acceleration_millis: u32,
    pub cruise_millis: u32,
    pub deceleration_millis: u32,
    pub total_millis: u32,
}

impl MoveInfo {
    /// 估算梯形速度曲线的各阶段耗时
    pub fn estimate_duration(&self, geometry: &MotionGeometry) -> MoveDuration {
        let acceleration = self.acceleration as f32 / 60.0;
        let velocity = self.velocity as f32 / 60.0;
        let cycles = geometry.pulses_to_cycles(self.distance);

        if acceleration <= 0.0 || velocity <= 0.0 || cycles <= 0.0 {
            return MoveDuration {
                acceleration_millis: 0,
                cruise_millis: 0,
                deceleration_millis: 0,
                total_millis: 0,
            };
        }

        let full_accel_distance = velocity * velocity / acceleration;
        let (accel_time, cruise_time, decel_time) = if cycles <= full_accel_distance {
            let peak_velocity = sqrt_f32(cycles * acceleration);
            let accel_time = peak_velocity / acceleration;
            (accel_time, 0.0, accel_time)
        } else {
            let accel_time = velocity / acceleration;
            let accel_distance = 0.5 * velocity * accel_time;
            let cruise_distance = (cycles - 2.0 * accel_distance).max(0.0);
            let cruise_time = cruise_distance / velocity;
            (accel_time, cruise_time, accel_time)
        };

        let acceleration_millis = seconds_to_millis(accel_time);
        let cruise_millis = seconds_to_millis(cruise_time);
        let deceleration_millis = seconds_to_millis(decel_time);

        MoveDuration {
            acceleration_millis,
            cruise_millis,
            deceleration_millis,
            total_millis: acceleration_millis + cruise_millis + deceleration_millis,
        }
    }
}

/// 运动任务（方向+距离）
#[derive(Clone, Copy, Debug)]
pub struct MoveTask {
    pub direction: MoveDirection,
    pub distance_mill: f32,
}

fn seconds_to_millis(seconds: f32) -> u32 {
    (seconds.max(0.0) * 1000.0 + 0.5) as u32
}

fn sqrt_f32(value: f32) -> f32 {
    if value <= 0.0 {
        return 0.0;
    }
    let mut x = if value >= 1.0 { value } else { 1.0 };
    for _ in 0..8 {
        x = 0.5 * (x + value / x);
    }
    x
}
