mod step;

use crate::component::step_motor::general::IOPort;
use crate::system::chassis::move_task::MoveTask;

pub struct MecanumChassisStepBus<T: IOPort> {
    left_front_dir: T,
    right_front_dir: T,
    left_back_dir: T,
    right_back_dir: T,
    step: T,
    motor_distance: f32,
    radius: f32,
    sub_division: u32,
    current_steps: u32,
    target_steps: u32,
}

impl<T: IOPort> MecanumChassisStepBus<T> {
    pub fn new(
        left_front_dir: T,
        right_front_dir: T,
        left_back_dir: T,
        right_back_dir: T,
        step: T,
        motor_distance: f32,
        radius: f32,
        sub_division: u32,
    ) -> Self {
        Self {
            left_front_dir,
            right_front_dir,
            left_back_dir,
            right_back_dir,
            step,
            motor_distance,
            radius,
            sub_division,
            current_steps:0,
            target_steps:0,
        }
    }

    pub async fn run_task(&mut self, task: MoveTask) {
        self.move_action(task);
        self.run().await;
    }
}
