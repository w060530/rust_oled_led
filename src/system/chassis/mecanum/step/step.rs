use crate::component::step_motor::general::IOPort;
use crate::system::chassis::mecanum::step::{MecanumChassisStepBus};
use crate::system::chassis::move_task::{MoveDirection, MoveTask};
use embassy_stm32::gpio::Level;
use embassy_time::Timer;


impl<T: IOPort> MecanumChassisStepBus<T> {
    fn move_forward(&mut self) {
        self.left_front_dir.set_level(Level::High);
        self.right_front_dir.set_level(Level::High);
        self.left_back_dir.set_level(Level::High);
        self.right_back_dir.set_level(Level::High);
    }

    fn move_backward(&mut self) {
        self.left_front_dir.set_level(Level::Low);
        self.right_front_dir.set_level(Level::Low);
        self.left_back_dir.set_level(Level::Low);
        self.right_back_dir.set_level(Level::Low);
    }

    fn turn_left(&mut self) {
        self.left_front_dir.set_level(Level::Low);
        self.left_back_dir.set_level(Level::Low);
        self.right_front_dir.set_level(Level::High);
        self.right_back_dir.set_level(Level::High);
    }

    fn turn_right(&mut self) {
        self.left_front_dir.set_level(Level::High);
        self.left_back_dir.set_level(Level::High);
        self.right_front_dir.set_level(Level::Low);
        self.right_back_dir.set_level(Level::Low);
    }

    fn move_left(&mut self) {
        self.left_front_dir.set_level(Level::Low);
        self.right_front_dir.set_level(Level::High);
        self.left_back_dir.set_level(Level::High);
        self.right_back_dir.set_level(Level::Low);
    }

    fn move_right(&mut self) {
        self.left_front_dir.set_level(Level::High);
        self.right_front_dir.set_level(Level::Low);
        self.left_back_dir.set_level(Level::Low);
        self.right_back_dir.set_level(Level::High);
    }

    fn reset(&mut self) {
        self.current_steps = 0;
        self.target_steps = 0;
    }

    fn set_steps(&mut self, steps: u32) {
        self.current_steps = 0;
        self.target_steps = steps;
    }

    fn is_move_complete(&self) -> bool {
        self.current_steps >= self.target_steps
    }

    async fn step_once(&mut self, delay: f32) {
        let millis = delay / 1000.0 / 2.0;
        let micros = delay - millis / 2.0 * 1000.0;
        self.step.set_level(Level::High);
        Timer::after_millis(millis as u64).await;
        Timer::after_micros(micros as u64).await;
        self.step.set_level(Level::Low);
        Timer::after_millis(millis as u64).await;
        Timer::after_micros(micros as u64).await;
    }

    async fn nano_update(&mut self) {
        if !self.is_move_complete() {
            self.step_once(25000.0).await;
            self.current_steps += 1;
        }
        else {
            self.reset();
        }
    }

    async fn micro_update(&mut self) {
        if !self.is_move_complete() {
            self.step_once(10000.0).await;
            self.current_steps += 1;
        }
        else {
            self.reset();
        }
    }

    async fn stable_update(&mut self) {
        let remaining_steps = self.target_steps - self.current_steps;
        if remaining_steps < 7 {
            self.step_once(1000.0 * (10 - (self.target_steps - self.current_steps)) as f32).await;
            self.current_steps += 1;
            return;
        }
        if !self.is_move_complete() {
            self.step_once(3000.0).await;
            self.current_steps += 1;
        }
        else {
            self.reset();
        }
    }

    async fn update(&mut self) {
        let remaining_steps = self.target_steps - self.current_steps;
        if remaining_steps < 5 {
            self.nano_update().await;
            return;
        }
        if remaining_steps < 200 {
            self.micro_update().await;
            return;
        }
        self.stable_update().await;
    }


    pub(super) fn move_action(&mut self, task: MoveTask) {
        let min_step = self.radius / self.sub_division as f32;
        match task.direction {
            MoveDirection::Forward => self.move_forward(),
            MoveDirection::Backward => self.move_backward(),
            MoveDirection::Left => self.move_left(),
            MoveDirection::Right => self.move_right(),
            MoveDirection::RotateLeft => self.turn_left(),
            MoveDirection::RotateRight => self.turn_right(),
            _ => panic!(),
        }
        if task.direction == MoveDirection::RotateLeft
            || task.direction == MoveDirection::RotateRight
        {
            let fix = task.distance_mill * 1.4142;
            let rotate_angle = task.distance_mill / 180.0 * core::f32::consts::PI;
            let steps = (rotate_angle * self.motor_distance / min_step / fix
                * self.sub_division as f32) as u32;
            self.set_steps(steps);
        } else {
            let steps = (task.distance_mill / min_step / self.sub_division as f32) as u32;
            self.set_steps(steps);
        }
    }

    pub(super) async  fn run(&mut self) {
        while !self.is_move_complete() {
            self.update().await;
        }
    }
}
