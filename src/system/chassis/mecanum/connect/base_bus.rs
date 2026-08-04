use crate::component::step_motor::connect::{AddressedStepCommand, Command};
use crate::system::chassis::move_task::{MotionGeometry, MoveDirection, MoveDuration, MoveInfo};
use embassy_stm32::gpio::Output;
use embassy_stm32::mode::Blocking;
use embassy_stm32::usart::Uart;

const LF: usize = 0;
const RF: usize = 1;
const LB: usize = 2;
const RB: usize = 3;

#[derive(defmt::Format, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusError {
    Io,
    InvalidResponse,
}

pub trait BusIO {
    fn write(&mut self, data: &[u8]) -> Result<(), BusError>;
    fn blocking_flush(&mut self) ->  Result<(), BusError>;
}

pub trait Rs485FlowControl {
    fn set_transmit(&mut self, enabled: bool);
}

impl<'d> BusIO for Uart<'d, Blocking> {
    fn write(&mut self, data: &[u8]) -> Result<(), BusError> {
        self.blocking_write(data).map_err(|_| BusError::Io)
    }

    fn blocking_flush(&mut self) -> Result<(), BusError> {
        self.blocking_flush().map_err(|_| BusError::Io)
    }
}

impl<'d> Rs485FlowControl for Output<'d> {
    fn set_transmit(&mut self, enabled: bool) {
        if enabled {
            self.set_high();
        } else {
            self.set_low();
        }
    }
}

pub struct BaseBus<BUS, MOTOR>
where
    BUS: BusIO,
    MOTOR: AddressedStepCommand + Copy,
{
    bus: BUS,
    motors: [MOTOR; 4],
    standard_directions: [bool; 4],
    current_directions: [bool; 4],
    geometry: MotionGeometry,
}

impl<BUS, MOTOR> BaseBus<BUS, MOTOR>
where
    BUS: BusIO,
    MOTOR: AddressedStepCommand + Copy,
{
    pub fn new(bus: BUS, motors: [MOTOR; 4], standard_directions: [bool; 4], geometry: MotionGeometry) -> Self {
        Self {
            bus,
            motors,
            standard_directions,
            current_directions: standard_directions,
            geometry,
        }
    }

    pub fn bus_mut(&mut self) -> &mut BUS {
        &mut self.bus
    }

    pub fn set_rotate_fix_factor(&mut self, factor: f32) {
        self.geometry.rotate_fix_factor = factor;
    }

    pub fn set_sub_division(&mut self, sub_division: u8) -> Result<(), BusError> {
        self.geometry.sub_division = sub_division;
        for motor in self.motors {
            self.send(motor.set_sub_division(sub_division))?;
        }
        Ok(())
    }

    pub fn enable_all(&mut self) -> Result<(), BusError> {
        for motor in self.motors {
            self.send(motor.set_enable(true))?;
        }
        Ok(())
    }

    pub fn all_clear(&mut self) -> Result<(), BusError> {
        for motor in self.motors {
            self.send(motor.clear())?;
        }
        Ok(())
    }

    pub fn move_action(&mut self, direction: MoveDirection, distance_mill: f32) -> Result<MoveInfo, BusError> {
        self.all_clear()?;

        let move_info = if matches!(direction, MoveDirection::RotateLeft | MoveDirection::RotateRight) {
            let move_info = self.get_move_info_by_direction(direction, distance_mill);
            match direction {
                MoveDirection::RotateLeft => self.turn_left(move_info)?,
                MoveDirection::RotateRight => self.turn_right(move_info)?,
                _ => {}
            }
            move_info
        } else {
            let move_info = self.get_move_info_by_direction(direction, distance_mill);
            match direction {
                MoveDirection::Forward => self.move_forward(move_info)?,
                MoveDirection::Backward => self.move_backward(move_info)?,
                MoveDirection::Left => self.move_left(move_info)?,
                MoveDirection::Right => self.move_right(move_info)?,
                MoveDirection::LeftForward => self.move_left_forward(move_info)?,
                MoveDirection::RightForward => self.move_right_forward(move_info)?,
                MoveDirection::LeftBackward => self.move_left_backward(move_info)?,
                MoveDirection::RightBackward => self.move_right_backward(move_info)?,
                MoveDirection::RotateLeft | MoveDirection::RotateRight => unreachable!(),
            }
            move_info
        };

        self.send(MOTOR::run_sync_task(0))?;
        Ok(move_info)
    }

    pub fn run_task_wait_time(
        &mut self,
        direction: MoveDirection,
        distance_mill: f32,
    ) -> Result<u32, BusError> {
        let info = self.move_action(direction, distance_mill)?;
        Ok(self.estimate_duration(info).total_millis)
    }

    pub fn estimate_duration(&self, info: MoveInfo) -> MoveDuration {
        info.estimate_duration(&self.geometry)
    }

    /// 单电机测试：直接给指定电机发位置命令（绕过底盘运动学，调试用）
    pub fn single_motor_move(
        &mut self,
        motor_index: u8,
        dir: bool,
        pulses: u32,
    ) -> Result<(), BusError> {
        let idx = (motor_index - 1) as usize;
        let motor = self.motors[idx];
        let acc: u8 = 5;
        let vel: u16 = 30;
        self.send(motor.set_position(pulses, dir, acc as u16, vel, true))?;
        self.send(MOTOR::run_sync_task(0))?;
        Ok(())
    }

    /// 单电机测试（立即执行模式，不缓存，不广播）
    pub fn single_motor_move_immediate(
        &mut self,
        motor_index: u8,
        dir: bool,
        pulses: u32,
    ) -> Result<(), BusError> {
        let idx = (motor_index - 1) as usize;
        let motor = self.motors[idx];
        let acc: u8 = 5;
        let vel: u16 = 30;
        self.send(motor.set_position(pulses, dir, acc as u16, vel, false))?;
        Ok(())
    }

    pub fn get_move_info(&self, distance_mill: f32, factor: f32) -> MoveInfo {
        self.geometry.get_move_info(distance_mill, factor)
    }

    pub fn get_move_info_by_direction(&self, direction: MoveDirection, distance_mill: f32) -> MoveInfo {
        self.geometry.get_move_info_by_direction(direction, distance_mill)
    }

    fn move_forward(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions = self.standard_directions;
        self.set_corp_task([LF, RF, LB, RB], info)
    }

    fn move_backward(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions = self.standard_directions.map(|dir| !dir);
        self.set_corp_task([LF, RF, LB, RB], info)
    }

    fn turn_right(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions = [
            self.standard_directions[LF],
            !self.standard_directions[RF],
            self.standard_directions[LB],
            !self.standard_directions[RB],
        ];
        self.set_corp_task([LF, RF, LB, RB], info)
    }

    fn turn_left(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions = [
            !self.standard_directions[LF],
            self.standard_directions[RF],
            !self.standard_directions[LB],
            self.standard_directions[RB],
        ];
        self.set_corp_task([LF, RF, LB, RB], info)
    }

    fn move_left(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions = [
            self.standard_directions[LF],
            !self.standard_directions[RF],
            !self.standard_directions[LB],
            self.standard_directions[RB],
        ];
        self.set_corp_task([LF, RF, LB, RB], info)
    }

    fn move_right(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions = [
            !self.standard_directions[LF],
            self.standard_directions[RF],
            self.standard_directions[LB],
            !self.standard_directions[RB],
        ];
        self.set_corp_task([LF, RF, LB, RB], info)
    }

    fn move_right_forward(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions[LF] = self.standard_directions[LF];
        self.current_directions[RB] = !self.standard_directions[RB];
        self.set_corp_task([LF, RB], info)
    }

    fn move_left_forward(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions[RF] = self.standard_directions[RF];
        self.current_directions[LB] = !self.standard_directions[LB];
        self.set_corp_task([RF, LB], info)
    }

    fn move_right_backward(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions[RF] = !self.standard_directions[RF];
        self.current_directions[LB] = self.standard_directions[LB];
        self.set_corp_task([RF, LB], info)
    }

    fn move_left_backward(&mut self, info: MoveInfo) -> Result<(), BusError> {
        self.current_directions[LF] = !self.standard_directions[LF];
        self.current_directions[RB] = self.standard_directions[RB];
        self.set_corp_task([LF, RB], info)
    }

    fn set_corp_task<const N: usize>(&mut self, indexes: [usize; N], info: MoveInfo) -> Result<(), BusError> {
        for index in indexes {
            let motor = self.motors[index];
            let dir = self.current_directions[index];
            #[cfg(debug_assertions)]
            defmt::println!(
                "set task motor={} dir={} acc={} vel={} dist={}",
                index,
                dir,
                info.acceleration,
                info.velocity,
                info.distance
            );
            self.send(motor.set_position(
                info.distance,
                dir,
                info.acceleration as u16,
                info.velocity,
                true,
            ))?;
        }
        Ok(())
    }

    fn send(&mut self, command: Command) -> Result<(), BusError> {
        #[cfg(debug_assertions)]
        defmt::println!("tx write [{:x}]", &command.data[..command.size]);

        let write_result = self.bus.write(&command.data[..command.size]);
        #[cfg(debug_assertions)]
        if let Err(err) = &write_result {
            defmt::println!("tx write err: {:?}", err);
        }
        write_result?;

        let flush_result = self.bus.blocking_flush();
        #[cfg(debug_assertions)]
        match &flush_result {
            Ok(()) => defmt::println!("transmit ok"),
            Err(err) => defmt::println!("tx flush err: {:?}", err),
        }
        flush_result
    }
}
