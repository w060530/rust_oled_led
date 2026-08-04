use crate::component::step_motor::connect::{AddressedStepCommand, Command, StepCommandTrait};

#[derive(Clone, Copy, Debug)]
pub struct ZdtXHandle {
    pub addr: u8,
}

impl ZdtXHandle {
    pub fn new(addr: u8) -> Self {
        Self { addr }
    }

    pub fn modify_motor_id(&self, id: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; // 当前地址
        cmd[1] = 0xAE; // 功能码
        cmd[2] = 0x4B; // 辅助码
        cmd[3] = true as u8; // svF 固定为 true，掉电保存
        cmd[4] = id; // 新地址
        cmd[5] = 0x6B; // 校验字节
        cmd.size = 6;

        cmd
    }
}

impl StepCommandTrait for ZdtXHandle {
    fn reset_zero_point(&self) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0x93;
        cmd[2] = 0x88;
        cmd[3] = false as u8; // 是否存储标志，false为不存储，true为存储
        cmd[4] = 0x6B;
        cmd.size = 5;

        cmd
    }

    fn set_enable(&self, enabled: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xF3;
        cmd[2] = 0xAB;
        cmd[3] = enabled as u8;
        cmd[4] = 0x6B;
        cmd.size = 5;

        cmd
    }

    fn set_velocity(&self, velocity: u16, dir: bool, acc: u16, sync: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xF6;
        cmd[2] = dir as u8;
        cmd[3] = (acc >> 8) as u8;
        cmd[4] = acc as u8;
        cmd[5] = (velocity >> 8) as u8;
        cmd[6] = velocity as u8;
        cmd[7] = sync as u8;
        cmd[8] = 0x6B;
        cmd.size = 9;

        cmd
    }

    fn set_position(&self, position: u32, dir: bool, acc: u16, velocity: u16, sync: bool) -> Command {
        let mut cmd = Command::new();

        cmd[0] = self.addr;
        cmd[1] = 0xFD;
        cmd[2] = dir as u8;
        cmd[3] = (acc >> 8) as u8;
        cmd[4] = acc as u8;
        cmd[5] = (acc >> 8) as u8;
        cmd[6] = acc as u8;
        cmd[7] = (velocity >> 8) as u8;
        cmd[8] = velocity as u8;
        cmd[9] = (position >> 24) as u8;
        cmd[10] = (position >> 16) as u8;
        cmd[11] = (position >> 8) as u8;
        cmd[12] = position as u8;
        cmd[13] = 0;
        cmd[14] = sync as u8;
        cmd[15] = 0x6B;
        cmd.size = 16;

        cmd
    }

    fn stop_now(&self) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xFE;
        cmd[2] = 0x98;
        cmd[3] = 0x01;
        cmd[4] = 0x6B;
        cmd.size = 5;

        cmd
    }

    fn run_sync_task(addr: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = addr;
        cmd[1] = 0xFF;
        cmd[2] = 0x66;
        cmd[3] = 0x6B;
        cmd.size = 4;

        cmd
    }

    fn set_sub_division(&self, sub_division: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0x84;
        cmd[2] = 0x8A;
        cmd[3] = true as u8;
        cmd[4] = sub_division;
        cmd[5] = 0x6B;
        cmd.size = 6;

        cmd
    }

    fn calibrate(&self) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; // 地址
        cmd[1] = 0x06; // 功能码
        cmd[2] = 0x45; // 辅助码
        cmd[3] = 0x6B; // 校验字节
        cmd.size = 4;

        cmd
    }

    fn clear(&self) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; // 地址
        cmd[1] = 0x0A; // 功能码
        cmd[2] = 0x6D; // 辅助码
        cmd[3] = 0x6B; // 校验字节
        cmd.size = 4;

        cmd
    }
}

impl AddressedStepCommand for ZdtXHandle {
    fn address(&self) -> u8 {
        self.addr
    }
}
