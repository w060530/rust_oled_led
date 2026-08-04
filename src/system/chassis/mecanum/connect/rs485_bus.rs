use crate::component::step_motor::connect::AddressedStepCommand;
use crate::system::chassis::mecanum::connect::{
    BaseBus, BusError, BusIO, MotionGeometry, Rs485FlowControl,
};
use crate::system::chassis::move_task::{MoveDirection, MoveDuration, MoveInfo};

pub struct MecanumChassisRs485Bus<BUS, FLOW, MOTOR>
where
    BUS: BusIO,
    FLOW: Rs485FlowControl,
    MOTOR: AddressedStepCommand + Copy,
{
    base: BaseBus<BUS, MOTOR>,
    flow_control: FLOW,
}

impl<BUS, FLOW, MOTOR> MecanumChassisRs485Bus<BUS, FLOW, MOTOR>
where
    BUS: BusIO,
    FLOW: Rs485FlowControl,
    MOTOR: AddressedStepCommand + Copy,
{
    pub fn new(
        bus: BUS,
        flow_control: FLOW,
        motors: [MOTOR; 4],
        standard_directions: [bool; 4],
        geometry: MotionGeometry,
    ) -> Self {
        Self {
            base: BaseBus::new(bus, motors, standard_directions, geometry),
            flow_control,
        }
    }

    pub fn set_sub_division(&mut self, sub_division: u8) -> Result<(), BusError> {
        self.with_transmit(|base| base.set_sub_division(sub_division))
    }

    pub fn run_task(&mut self, direction: MoveDirection, distance_mill: f32) -> Result<MoveInfo, BusError> {
        self.with_transmit(|base| {
            base.enable_all()?;
            base.move_action(direction, distance_mill)
        })
    }

    pub fn run_task_no_check(
        &mut self,
        direction: MoveDirection,
        distance_mill: f32,
    ) -> Result<MoveInfo, BusError> {
        self.run_task(direction, distance_mill)
    }

    pub fn run_task_wait_time(
        &mut self,
        direction: MoveDirection,
        distance_mill: f32,
    ) -> Result<u32, BusError> {
        self.with_transmit(|base| base.run_task_wait_time(direction, distance_mill))
    }

    pub fn estimate_duration(&self, info: MoveInfo) -> MoveDuration {
        self.base.estimate_duration(info)
    }

    /// 单电机测试（调试用，绕过底盘运动学）
    pub fn single_motor_move(
        &mut self,
        motor_index: u8,
        dir: bool,
        pulses: u32,
    ) -> Result<(), BusError> {
        self.with_transmit(|base| base.single_motor_move(motor_index, dir, pulses))
    }

    /// 单电机测试（立即执行模式，不缓存，不广播）
    pub fn single_motor_move_immediate(
        &mut self,
        motor_index: u8,
        dir: bool,
        pulses: u32,
    ) -> Result<(), BusError> {
        self.with_transmit(|base| base.single_motor_move_immediate(motor_index, dir, pulses))
    }

    pub fn with_transmit<T>(
        &mut self,
        f: impl FnOnce(&mut BaseBus<BUS, MOTOR>) -> Result<T, BusError>,
    ) -> Result<T, BusError> {
        #[cfg(debug_assertions)]
        defmt::println!("rs485 tx enable");
        self.flow_control.set_transmit(true);
        let result = f(&mut self.base);
        #[cfg(debug_assertions)]
        match &result {
            Ok(_) => defmt::println!("rs485 tx work ok"),
            Err(err) => defmt::println!("rs485 tx work err: {:?}", err),
        }
        #[cfg(debug_assertions)]
        defmt::println!("rs485 tx disable");
        self.flow_control.set_transmit(false);
        result
    }
}
