mod data;
mod paw3395;
mod paw3395_sequence;
mod traits;

pub use data::{MotionBurst, MotionSample};
pub use paw3395::{Paw3395, Paw3395Register};
pub use traits::{
    ChipSelectPin, DelayUs, MotionInputPin, MotionSensor, MotionSensorCallback,
    OpticalRegisterAccess, OpticalSensorError, SpiDeviceBus,
};
