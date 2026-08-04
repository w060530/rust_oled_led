use super::{MotionBurst, MotionSample};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpticalSensorError<SpiError, CsError> {
    Spi(SpiError),
    ChipSelect(CsError),
    InitTimeout,
}

pub trait SpiDeviceBus {
    type Error;

    fn write(&mut self, bytes: &[u8]) -> Result<(), Self::Error>;
    fn transfer_in_place(&mut self, bytes: &mut [u8]) -> Result<(), Self::Error>;
}

pub trait ChipSelectPin {
    type Error;

    fn set_low(&mut self) -> Result<(), Self::Error>;
    fn set_high(&mut self) -> Result<(), Self::Error>;
}

pub trait DelayUs {
    fn delay_us(&mut self, us: u32);
}

pub trait MotionInputPin {
    fn is_motion_active(&self) -> bool;
}

pub trait OpticalRegisterAccess {
    type Error;

    fn read_register(&mut self, address: u8) -> Result<u8, Self::Error>;
    fn write_register(&mut self, address: u8, value: u8) -> Result<(), Self::Error>;
}

pub trait MotionSensor {
    type Error;

    fn read_motion(&mut self) -> Result<MotionSample, Self::Error>;
    fn poll_motion(&mut self) -> Result<MotionSample, Self::Error> {
        self.read_motion()
    }
    fn read_motion_burst(&mut self) -> Result<MotionBurst, Self::Error>;
}

pub trait MotionSensorCallback {
    type Error;

    fn on_motion<F>(&mut self, callback: F) -> Result<bool, Self::Error>
    where
        F: FnOnce(MotionSample);
}
