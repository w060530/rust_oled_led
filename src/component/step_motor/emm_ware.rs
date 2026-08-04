//! Emm_V5 闭环步进电机驱动 — RS485 命令帧构建
//!
//! 适配：ZDT_X42S（Emm 5.0 固件）+ Y42 系列
//! 帧格式：地址(1B) + 功能码(1B) + [命令码(1B)] + 数据(N B) + 校验(1B, 0x6B)
//!
//! ZdtEmmHandle 只负责构造命令帧字节，不持有硬件，由上层负责发送。

use crate::component::step_motor::connect::{AddressedStepCommand, Command, StepCommandTrait};

// ================================================================
// 类型安全枚举
// ================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    Cw = 0,
    Ccw = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PosMode {
    Absolute = 0,
    Relative = 1,
    RelativeRealTime = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SyncMode {
    Immediate = 0,
    Cached = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OriginMode {
    StallApproach = 0,
    Stall = 1,
    StallLimit = 2,
    StallLimitReturn = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SysParam {
    VBus = 5,
    CBus = 6,
    CPhA = 7,
    Enco = 8,
    ClkC = 9,
    Encl = 10,
    ClkI = 11,
    TPos = 12,
    SPos = 13,
    Vel = 14,
    CPos = 15,
    PErr = 16,
    VBat = 17,
    Temp = 18,
    Flag = 19,
    OFlag = 20,
    OAf = 21,
    Pin = 22,
}

// ================================================================
// 常量
// ================================================================

pub const CHECKSUM: u8 = 0x6B;
pub const BROADCAST_ADDR: u8 = 0;
pub const PULSE_PER_REV: u32 = 3200;
pub const POS_RANGE: u32 = 65536;

pub const MOTOR_1: u8 = 1;
pub const MOTOR_2: u8 = 2;
pub const MOTOR_3: u8 = 3;
pub const MOTOR_4: u8 = 4;

// ================================================================
// ZdtEmmHandle
// ================================================================

/// Emm_V5 步进电机协议句柄，只负责生成 Command 帧
#[derive(Clone, Copy, Debug)]
pub struct ZdtEmmHandle {
    pub addr: u8,
}

impl ZdtEmmHandle {
    pub fn new(addr: u8) -> Self {
        Self { addr }
    }

    // === 内部工具 ===

    fn cmd2(&self, func: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = func;
        cmd[2] = CHECKSUM;
        cmd.size = 3;
        cmd
    }

    fn cmd3(&self, func: u8, sub: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = func;
        cmd[2] = sub;
        cmd[3] = CHECKSUM;
        cmd.size = 4;
        cmd
    }

    fn cmd4(&self, func: u8, sub: u8, d0: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = func;
        cmd[2] = sub;
        cmd[3] = d0;
        cmd[4] = CHECKSUM;
        cmd.size = 5;
        cmd
    }

    // ============================================================
    // 一、系统控制类
    // ============================================================

    /// 编码器校准
    pub fn calibrate(&self) -> Command {
        self.cmd3(0x06, 0x45)
    }

    /// 复位电机（⚠️ Y42 专用）
    pub fn reset_motor(&self) -> Command {
        self.cmd3(0x08, 0x97)
    }

    /// 当前位置清零
    pub fn clear(&self) -> Command {
        self.cmd3(0x0A, 0x6D)
    }

    /// 清除堵转保护
    pub fn reset_clog_pro(&self) -> Command {
        self.cmd3(0x0E, 0x52)
    }

    /// 恢复出厂设置
    pub fn restore_motor(&self) -> Command {
        self.cmd3(0x0F, 0x5F)
    }

    /// 电机使能/失能
    pub fn en_control(&self, state: bool, sync: SyncMode) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xF3;
        cmd[2] = 0xAB;
        cmd[3] = state as u8;
        cmd[4] = sync as u8;
        cmd[5] = CHECKSUM;
        cmd.size = 6;
        cmd
    }

    // ============================================================
    // 二、运动控制类
    // ============================================================

    /// 速度模式（持续旋转）
    pub fn vel_control(&self, dir: Direction, vel: u16, acc: u8, sync: SyncMode) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xF6;
        cmd[2] = dir as u8;
        cmd[3] = (vel >> 8) as u8;
        cmd[4] = vel as u8;
        cmd[5] = acc;
        cmd[6] = sync as u8;
        cmd[7] = CHECKSUM;
        cmd.size = 8;
        cmd
    }

    /// 位置模式控制
    #[allow(clippy::too_many_arguments)]
    pub fn pos_control(
        &self,
        dir: Direction,
        vel: u16,
        acc: u8,
        clk: u32,
        mode: PosMode,
        sync: SyncMode,
    ) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xFD;
        cmd[2] = dir as u8;
        cmd[3] = (vel >> 8) as u8;
        cmd[4] = vel as u8;
        cmd[5] = acc;
        cmd[6] = (clk >> 24) as u8;
        cmd[7] = (clk >> 16) as u8;
        cmd[8] = (clk >> 8) as u8;
        cmd[9] = clk as u8;
        cmd[10] = mode as u8;
        cmd[11] = sync as u8;
        cmd[12] = CHECKSUM;
        cmd.size = 13;
        cmd
    }

    /// 设置快速位置模式参数
    pub fn set_qpos_params(&self, vel: u16, acc: u8, mode: PosMode, sync: SyncMode) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xF1;
        cmd[2] = (vel >> 8) as u8;
        cmd[3] = vel as u8;
        cmd[4] = acc;
        cmd[5] = mode as u8;
        cmd[6] = sync as u8;
        cmd[7] = CHECKSUM;
        cmd.size = 8;
        cmd
    }

    /// 快速位置模式
    pub fn qpos_control(&self, clk: i32) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xFC;
        cmd[2] = (clk >> 24) as u8;
        cmd[3] = (clk >> 16) as u8;
        cmd[4] = (clk >> 8) as u8;
        cmd[5] = clk as u8;
        cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    /// 紧急停止
    pub fn stop_now(&self, sync: SyncMode) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0xFE;
        cmd[2] = 0x98;
        cmd[3] = sync as u8;
        cmd[4] = CHECKSUM;
        cmd.size = 5;
        cmd
    }

    /// 同步运动触发（广播）
    pub fn synchronous_motion() -> Command {
        let mut cmd = Command::new();
        cmd[0] = BROADCAST_ADDR;
        cmd[1] = 0xFF;
        cmd[2] = 0x66;
        cmd[3] = CHECKSUM;
        cmd.size = 4;
        cmd
    }

    // ============================================================
    // 三、归零相关
    // ============================================================

    pub fn origin_set_o(&self, svf: bool) -> Command {
        self.cmd4(0x93, 0x88, svf as u8)
    }

    pub fn origin_trigger_return(&self, o_mode: OriginMode, sync: SyncMode) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr;
        cmd[1] = 0x9A;
        cmd[2] = o_mode as u8;
        cmd[3] = sync as u8;
        cmd[4] = CHECKSUM;
        cmd.size = 5;
        cmd
    }

    pub fn origin_interrupt(&self) -> Command {
        self.cmd3(0x9C, 0x48)
    }

    pub fn origin_read_params(&self) -> Command {
        self.cmd2(0x22)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn origin_modify_params(
        &self, svf: bool, o_mode: OriginMode, o_dir: Direction,
        o_vel: u16, o_tm: u32, sl_vel: u16, sl_ma: u16, sl_ms: u16, potf: bool,
    ) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x4B; cmd[2] = svf as u8;
        cmd[3] = o_mode as u8; cmd[4] = o_dir as u8;
        cmd[5] = (o_vel >> 8) as u8; cmd[6] = o_vel as u8;
        cmd[7] = (o_tm >> 24) as u8; cmd[8] = (o_tm >> 16) as u8;
        cmd[9] = (o_tm >> 8) as u8; cmd[10] = o_tm as u8;
        cmd[11] = (sl_vel >> 8) as u8; cmd[12] = sl_vel as u8;
        cmd[13] = (sl_ma >> 8) as u8; cmd[14] = sl_ma as u8;
        cmd[15] = (sl_ms >> 8) as u8; cmd[16] = sl_ms as u8;
        cmd[17] = potf as u8; cmd[18] = CHECKSUM;
        cmd.size = 19;
        cmd
    }

    pub fn origin_read_sl_rp(&self) -> Command {
        self.cmd2(0x3F)
    }

    pub fn origin_modify_sl_rp(&self, svf: bool, sl_rp: u16) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x5E; cmd[2] = svf as u8;
        cmd[3] = (sl_rp >> 8) as u8; cmd[4] = sl_rp as u8;
        cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    // ============================================================
    // 四、系统参数读取
    // ============================================================

    pub fn read_sys_params(&self, param: SysParam) -> Command {
        self.cmd2(param as u8)
    }

    // ============================================================
    // 五、电机参数读写
    // ============================================================

    pub fn modify_motor_id(&self, svf: bool, id: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x4C; cmd[2] = 0xAE;
        cmd[3] = svf as u8; cmd[4] = id; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    /// 修改细分（🐛 使用正确的 Emm 协议码 0x4D,0x84）
    pub fn modify_micro_step(&self, svf: bool, mstep: u8) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x4D; cmd[2] = 0x84;
        cmd[3] = svf as u8; cmd[4] = mstep; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_pd_flag(&self, pdf: bool) -> Command {
        self.cmd4(0x4E, pdf as u8, 0x00)
    }

    pub fn modify_motor_type(&self, svf: bool, mottype: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x46; cmd[2] = 0x91;
        cmd[3] = svf as u8; cmd[4] = mottype as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_firmware_type(&self, svf: bool, fwtype: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x46; cmd[2] = 0x92;
        cmd[3] = svf as u8; cmd[4] = fwtype as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_ctrl_mode(&self, svf: bool, ctrl_mode: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x46; cmd[2] = 0x93;
        cmd[3] = svf as u8; cmd[4] = ctrl_mode as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_motor_dir(&self, svf: bool, dir: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x46; cmd[2] = 0x94;
        cmd[3] = svf as u8; cmd[4] = dir as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_lock_btn(&self, svf: bool, lock: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x46; cmd[2] = 0x95;
        cmd[3] = svf as u8; cmd[4] = lock as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_s_vel(&self, svf: bool, s_vel: bool) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x46; cmd[2] = 0x96;
        cmd[3] = svf as u8; cmd[4] = s_vel as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn modify_om_ma(&self, svf: bool, om_ma: u16) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x47; cmd[2] = 0x56; cmd[3] = svf as u8;
        cmd[4] = (om_ma >> 8) as u8; cmd[5] = om_ma as u8; cmd[6] = 0x00; cmd[7] = CHECKSUM;
        cmd.size = 8;
        cmd
    }

    pub fn modify_foc_ma(&self, svf: bool, foc_ma: u16) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x47; cmd[2] = 0x57; cmd[3] = svf as u8;
        cmd[4] = (foc_ma >> 8) as u8; cmd[5] = foc_ma as u8; cmd[6] = 0x00; cmd[7] = CHECKSUM;
        cmd.size = 8;
        cmd
    }

    pub fn read_pid_params(&self) -> Command {
        self.cmd2(0x21)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn modify_pid_params(&self, svf: bool, kp: u32, ki: u32, kd: u32) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x4A; cmd[2] = svf as u8;
        cmd[3] = (kp >> 24) as u8; cmd[4] = (kp >> 16) as u8; cmd[5] = (kp >> 8) as u8; cmd[6] = kp as u8;
        cmd[7] = (ki >> 24) as u8; cmd[8] = (ki >> 16) as u8; cmd[9] = (ki >> 8) as u8; cmd[10] = ki as u8;
        cmd[11] = (kd >> 24) as u8; cmd[12] = (kd >> 16) as u8; cmd[13] = (kd >> 8) as u8; cmd[14] = kd as u8;
        cmd[15] = CHECKSUM;
        cmd.size = 16;
        cmd
    }

    pub fn read_pos_window(&self) -> Command { self.cmd2(0x3E) }

    pub fn modify_pos_window(&self, svf: bool, prw: u16) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x5D; cmd[2] = svf as u8;
        cmd[3] = (prw >> 8) as u8; cmd[4] = prw as u8; cmd[5] = 0x00; cmd[6] = CHECKSUM;
        cmd.size = 7;
        cmd
    }

    pub fn read_otocp(&self) -> Command { self.cmd2(0x3D) }

    pub fn modify_otocp(&self, svf: bool, otp: u16, ocp: u16, time_ms: u16) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x5C; cmd[2] = svf as u8;
        cmd[3] = (otp >> 8) as u8; cmd[4] = otp as u8;
        cmd[5] = (ocp >> 8) as u8; cmd[6] = ocp as u8;
        cmd[7] = (time_ms >> 8) as u8; cmd[8] = time_ms as u8;
        cmd[9] = 0x00; cmd[10] = CHECKSUM;
        cmd.size = 11;
        cmd
    }

    pub fn read_heart_protect(&self) -> Command { self.cmd2(0x2A) }

    pub fn modify_heart_protect(&self, svf: bool, hp: u32) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x5B; cmd[2] = svf as u8;
        cmd[3] = (hp >> 24) as u8; cmd[4] = (hp >> 16) as u8;
        cmd[5] = (hp >> 8) as u8; cmd[6] = hp as u8; cmd[7] = CHECKSUM;
        cmd.size = 8;
        cmd
    }

    pub fn read_integral_limit(&self) -> Command { self.cmd2(0x44) }

    pub fn modify_integral_limit(&self, svf: bool, il: u32) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x5F; cmd[2] = svf as u8;
        cmd[3] = (il >> 24) as u8; cmd[4] = (il >> 16) as u8;
        cmd[5] = (il >> 8) as u8; cmd[6] = il as u8; cmd[7] = CHECKSUM;
        cmd.size = 8;
        cmd
    }

    pub fn read_dmx512_params(&self) -> Command { self.cmd2(0x41) }

    #[allow(clippy::too_many_arguments)]
    pub fn modify_dmx512_params(
        &self, svf: bool, tch: u16, nch: u8, mode: u8,
        vel: u16, acc: u16, vel_step: u16, pos_step: u32,
    ) -> Command {
        let mut cmd = Command::new();
        cmd[0] = self.addr; cmd[1] = 0x40; cmd[2] = svf as u8;
        cmd[3] = (tch >> 8) as u8; cmd[4] = tch as u8; cmd[5] = nch; cmd[6] = mode;
        cmd[7] = (vel >> 8) as u8; cmd[8] = vel as u8;
        cmd[9] = (acc >> 8) as u8; cmd[10] = acc as u8;
        cmd[11] = (vel_step >> 8) as u8; cmd[12] = vel_step as u8;
        cmd[13] = (pos_step >> 24) as u8; cmd[14] = (pos_step >> 16) as u8;
        cmd[15] = (pos_step >> 8) as u8; cmd[16] = pos_step as u8;
        cmd[17] = CHECKSUM;
        cmd.size = 18;
        cmd
    }

    // ============================================================
    // 六、综合信息读取
    // ============================================================

    pub fn read_system_state_params(&self) -> Command {
        self.cmd3(0x43, 0x7A)
    }

    pub fn read_motor_conf_params(&self) -> Command {
        self.cmd3(0x42, 0x6C)
    }
}

// ═══════════════════════════════════════════════════════════════
// Trait 实现
// ═══════════════════════════════════════════════════════════════

impl StepCommandTrait for ZdtEmmHandle {
    fn reset_zero_point(&self) -> Command {
        self.clear()
    }

    fn set_enable(&self, enabled: bool) -> Command {
        self.en_control(enabled, SyncMode::Immediate)
    }

    fn set_velocity(&self, velocity: u16, dir: bool, acc: u16, sync: bool) -> Command {
        self.vel_control(
            if dir { Direction::Cw } else { Direction::Ccw },
            velocity,
            acc as u8,
            if sync { SyncMode::Cached } else { SyncMode::Immediate },
        )
    }

    fn set_position(
        &self,
        position: u32,
        dir: bool,
        acc: u16,
        velocity: u16,
        sync: bool,
    ) -> Command {
        self.pos_control(
            if dir { Direction::Cw } else { Direction::Ccw },
            velocity,
            acc as u8,
            position,
            PosMode::Relative,
            if sync { SyncMode::Cached } else { SyncMode::Immediate },
        )
    }

    fn stop_now(&self) -> Command {
        self.stop_now(SyncMode::Immediate)
    }

    fn run_sync_task(_addr: u8) -> Command {
        ZdtEmmHandle::synchronous_motion()
    }

    fn set_sub_division(&self, sub_division: u8) -> Command {
        self.modify_micro_step(true, sub_division)
    }

    fn calibrate(&self) -> Command {
        self.cmd3(0x06, 0x45)
    }

    fn clear(&self) -> Command {
        self.cmd3(0x0A, 0x6D)
    }
}

impl AddressedStepCommand for ZdtEmmHandle {
    fn address(&self) -> u8 {
        self.addr
    }
}
