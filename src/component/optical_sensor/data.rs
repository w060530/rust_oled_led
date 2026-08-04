#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionSample {
    pub dx: i16,
    pub dy: i16,
    pub lift: bool,
    pub squal: u8,
    pub pixel_sum: u8,
    pub max_pixel: u8,
    pub min_pixel: u8,
    pub shutter: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionBurst {
    pub motion: bool,
    pub srom_run: bool,
    pub sample: MotionSample,
}

impl MotionBurst {
    pub const LEN: usize = 16;
    pub const ADDRESS: u8 = 0x16;

    pub fn from_bytes(bytes: [u8; Self::LEN]) -> Self {
        let flags = bytes[0];
        let motion = flags & 0x80 != 0;

        Self {
            motion,
            srom_run: flags & 0x40 != 0,
            sample: if motion {
                MotionSample {
                    dx: i16::from_le_bytes([bytes[2], bytes[3]]),
                    dy: i16::from_le_bytes([bytes[4], bytes[5]]),
                    lift: flags & 0x08 != 0,
                    squal: bytes[6],
                    pixel_sum: bytes[7],
                    min_pixel: bytes[8],
                    max_pixel: bytes[9],
                    shutter: u16::from_be_bytes([bytes[10], bytes[11]]),
                }
            } else {
                MotionSample::default()
            },
        }
    }
}
