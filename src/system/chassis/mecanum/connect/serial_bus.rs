use crate::component::step_motor::connect::AddressedStepCommand;
use crate::system::chassis::mecanum::connect::{BaseBus, BusError, BusIO, MotionGeometry};
use crate::system::chassis::move_task::{MoveDirection, MoveDuration, MoveInfo};

pub struct MecanumChassisSerialBus<BUS, MOTOR>
where
    BUS: BusIO,
    MOTOR: AddressedStepCommand + Copy,
{
    base: BaseBus<BUS, MOTOR>,
}

impl<BUS, MOTOR> MecanumChassisSerialBus<BUS, MOTOR>
where
    BUS: BusIO,
    MOTOR: AddressedStepCommand + Copy,
{
    pub fn new(bus: BUS, motors: [MOTOR; 4], standard_directions: [bool; 4], geometry: MotionGeometry) -> Self {
        Self {
            base: BaseBus::new(bus, motors, standard_directions, geometry),
        }
    }

    pub fn set_sub_division(&mut self, sub_division: u8) -> Result<(), BusError> {
        self.base.set_sub_division(sub_division)
    }

    pub fn run_task(&mut self, direction: MoveDirection, distance_mill: f32) -> Result<MoveInfo, BusError> {
        self.base.enable_all()?;
        self.base.move_action(direction, distance_mill)
    }

    pub fn run_task_wait_time(
        &mut self,
        direction: MoveDirection,
        distance_mill: f32,
    ) -> Result<u32, BusError> {
        self.base.enable_all()?;
        self.base.run_task_wait_time(direction, distance_mill)
    }

    pub fn estimate_duration(&self, info: MoveInfo) -> MoveDuration {
        self.base.estimate_duration(info)
    }
}
