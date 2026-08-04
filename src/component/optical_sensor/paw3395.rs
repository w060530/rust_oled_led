use super::{
    paw3395_sequence::{
        FINAL_SEQUENCE, INIT_SEQUENCE, INIT_STATUS_READY, INIT_STATUS_REGISTER, PRODUCT_ID_EXPECTED,
    },
    ChipSelectPin, DelayUs, MotionBurst, MotionInputPin, MotionSample, MotionSensor,
    MotionSensorCallback, OpticalRegisterAccess, OpticalSensorError, SpiDeviceBus,
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paw3395Register {
    ProductId = 0x00,
    Motion = 0x02,
    DeltaXL = 0x03,
    DeltaXH = 0x04,
    DeltaYL = 0x05,
    DeltaYH = 0x06,
    PowerUpReset = 0x3A,
    MotionBurst = 0x16,
}

pub struct Paw3395<SPI, CS, DELAY> {
    spi: SPI,
    cs: CS,
    delay: DELAY,
}

impl<SPI, CS, DELAY> Paw3395<SPI, CS, DELAY> {
    pub fn new(spi: SPI, cs: CS, delay: DELAY) -> Self {
        Self { spi, cs, delay }
    }

    pub fn release(self) -> (SPI, CS, DELAY) {
        (self.spi, self.cs, self.delay)
    }
}

impl<SPI, CS, DELAY, SpiError, CsError> Paw3395<SPI, CS, DELAY>
where
    SPI: SpiDeviceBus<Error = SpiError>,
    CS: ChipSelectPin<Error = CsError>,
    DELAY: DelayUs,
{
    const POWER_UP_DELAY_US: u32 = 60_000;
    const POST_WRITE_DELAY_US: u32 = 1;
    const POST_READ_DELAY_US: u32 = 20;
    const MOTION_READ_DELAY_US: u32 = 10;
    const BURST_READ_DELAY_US: u32 = 35;
    const INIT_MID_DELAY_US: u32 = 200;
    const INIT_STATUS_POLL_DELAY_US: u32 = 1_000;
    const INIT_STATUS_POLL_MAX: usize = 60;

    fn with_chip_selected<T>(
        &mut self,
        f: impl FnOnce(
            &mut SPI,
            &mut DELAY,
        ) -> Result<T, OpticalSensorError<SpiError, CsError>>,
    ) -> Result<T, OpticalSensorError<SpiError, CsError>> {
        self.cs
            .set_low()
            .map_err(OpticalSensorError::ChipSelect)?;

        let result = f(&mut self.spi, &mut self.delay);
        let cs_result = self
            .cs
            .set_high()
            .map_err(OpticalSensorError::ChipSelect);

        match (result, cs_result) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), _) => Err(error),
            (Ok(_), Err(error)) => Err(error),
        }
    }

    fn read_register_raw(&mut self, address: u8) -> Result<u8, OpticalSensorError<SpiError, CsError>> {
        self.with_chip_selected(|spi, delay| {
            spi.write(&[address & 0x7F])
                .map_err(OpticalSensorError::Spi)?;
            delay.delay_us(2);

            let mut buffer = [0xFF];
            spi.transfer_in_place(&mut buffer)
                .map_err(OpticalSensorError::Spi)?;
            delay.delay_us(Self::POST_READ_DELAY_US);
            Ok(buffer[0])
        })
    }

    fn write_register_raw(
        &mut self,
        address: u8,
        value: u8,
    ) -> Result<(), OpticalSensorError<SpiError, CsError>> {
        self.with_chip_selected(|spi, delay| {
            spi.write(&[address | 0x80, value])
                .map_err(OpticalSensorError::Spi)?;
            delay.delay_us(Self::POST_WRITE_DELAY_US);
            Ok(())
        })
    }

    fn write_sequence(&mut self, sequence: &[(u8, u8)]) -> Result<(), OpticalSensorError<SpiError, CsError>> {
        for &(address, value) in sequence {
            self.write_register_raw(address, value)?;
        }
        Ok(())
    }

    fn trigger_motion_read(&mut self) -> Result<(), OpticalSensorError<SpiError, CsError>> {
        self.write_register_raw(Paw3395Register::Motion as u8, 0x01)
    }

    pub fn init(&mut self) -> Result<(), OpticalSensorError<SpiError, CsError>> {
        self.write_register_raw(Paw3395Register::PowerUpReset as u8, 0x5A)?;
        self.delay.delay_us(Self::POWER_UP_DELAY_US);

        self.write_sequence(&INIT_SEQUENCE)?;
        self.delay.delay_us(Self::INIT_MID_DELAY_US);

        for _ in 0..Self::INIT_STATUS_POLL_MAX {
            if self.read_register_raw(INIT_STATUS_REGISTER)? == INIT_STATUS_READY {
                self.write_sequence(FINAL_SEQUENCE)?;
                return Ok(());
            }

            self.delay.delay_us(Self::INIT_STATUS_POLL_DELAY_US);
        }

        Err(OpticalSensorError::InitTimeout)
    }

    pub fn product_id(&mut self) -> Result<u8, OpticalSensorError<SpiError, CsError>> {
        self.read_register_raw(Paw3395Register::ProductId as u8)
    }

    pub fn is_expected_product(&mut self) -> Result<bool, OpticalSensorError<SpiError, CsError>> {
        Ok(self.product_id()? == PRODUCT_ID_EXPECTED)
    }

    pub fn read_motion_non_burst(
        &mut self,
    ) -> Result<MotionSample, OpticalSensorError<SpiError, CsError>> {
        self.trigger_motion_read()?;

        let motion = self.read_register_raw(Paw3395Register::Motion as u8)?;
        if motion & 0x80 == 0 {
            return Ok(MotionSample::default());
        }

        let dx = i16::from_le_bytes([
            self.read_register_raw(Paw3395Register::DeltaXL as u8)?,
            self.read_register_raw(Paw3395Register::DeltaXH as u8)?,
        ]);
        self.delay.delay_us(Self::MOTION_READ_DELAY_US);
        let dy = i16::from_le_bytes([
            self.read_register_raw(Paw3395Register::DeltaYL as u8)?,
            self.read_register_raw(Paw3395Register::DeltaYH as u8)?,
        ]);
        self.delay.delay_us(Self::MOTION_READ_DELAY_US);

        Ok(MotionSample {
            dx,
            dy,
            lift: motion & 0x08 != 0,
            ..MotionSample::default()
        })
    }

    pub fn read_motion_if_active<P: MotionInputPin>(
        &mut self,
        motion_pin: &P,
    ) -> Result<MotionSample, OpticalSensorError<SpiError, CsError>> {
        if !motion_pin.is_motion_active() {
            return Ok(MotionSample::default());
        }

        self.read_motion_non_burst()
    }
}

impl<SPI, CS, DELAY, SpiError, CsError> OpticalRegisterAccess for Paw3395<SPI, CS, DELAY>
where
    SPI: SpiDeviceBus<Error = SpiError>,
    CS: ChipSelectPin<Error = CsError>,
    DELAY: DelayUs,
{
    type Error = OpticalSensorError<SpiError, CsError>;

    fn read_register(&mut self, address: u8) -> Result<u8, Self::Error> {
        self.read_register_raw(address)
    }

    fn write_register(&mut self, address: u8, value: u8) -> Result<(), Self::Error> {
        self.write_register_raw(address, value)
    }
}

impl<SPI, CS, DELAY, SpiError, CsError> MotionSensor for Paw3395<SPI, CS, DELAY>
where
    SPI: SpiDeviceBus<Error = SpiError>,
    CS: ChipSelectPin<Error = CsError>,
    DELAY: DelayUs,
{
    type Error = OpticalSensorError<SpiError, CsError>;

    fn read_motion(&mut self) -> Result<MotionSample, Self::Error> {
        self.read_motion_non_burst()
    }

    fn poll_motion(&mut self) -> Result<MotionSample, Self::Error> {
        self.read_motion_non_burst()
    }

    fn read_motion_burst(&mut self) -> Result<MotionBurst, Self::Error> {
        self.with_chip_selected(|spi, delay| {
            spi.write(&[MotionBurst::ADDRESS])
                .map_err(OpticalSensorError::Spi)?;
            delay.delay_us(Self::BURST_READ_DELAY_US);

            let mut buffer = [0xFF; MotionBurst::LEN];
            spi.transfer_in_place(&mut buffer)
                .map_err(OpticalSensorError::Spi)?;
            Ok(MotionBurst::from_bytes(buffer))
        })
    }
}

impl<SPI, CS, DELAY, SpiError, CsError> MotionSensorCallback for Paw3395<SPI, CS, DELAY>
where
    SPI: SpiDeviceBus<Error = SpiError>,
    CS: ChipSelectPin<Error = CsError>,
    DELAY: DelayUs,
{
    type Error = OpticalSensorError<SpiError, CsError>;

    fn on_motion<F>(&mut self, callback: F) -> Result<bool, Self::Error>
    where
        F: FnOnce(MotionSample),
    {
        let sample = self.read_motion()?;
        if sample.dx == 0 && sample.dy == 0 {
            return Ok(false);
        }

        callback(sample);
        Ok(true)
    }
}
