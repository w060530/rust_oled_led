//! Emm_V5 闭环步进电机驱动库 — RS485 多电机总线版
//!
//! 移植自张大夫 Emm_V5.0 BSP 驱动（C 语言版）
//! 适用：STM32F407VG + Embassy 异步框架 + RS485 半双工总线
//!
//! ## 通信规格
//! - **物理层**：RS485 半双工，115200 8N1，`PA0`(TX/DI) + `PA1`(RX/RO) + `PA2`(DE/RE)
//! - **帧格式**：`地址(1B) + 功能码(1B) + [命令码(1B)] + 数据(N B) + 校验(1B, 0x6B)`
//! - **校验方式**：默认固定 0x6B
//! - **适配电机**：ZDT_X42S（闭环步进，Emm 5.0 固件），Y42 系列（部分函数仅 Y42 可用）
//!
//! ## 使用示例
//! ```ignore
//! let uart4 = Uart::new_blocking(p.USART4, p.PA1, p.PA0, Config::default()).unwrap();
//! let (tx, _rx) = uart4.split();
//! let de = Output::new(p.PA2, Level::Low, Speed::High);
//! let mut bus = MotorBus::new(tx, de);
//!
//! bus.en_control(1, true, SyncMode::Immediate)?;             // 使能 1 号电机
//! bus.pos_control(1, Direction::Cw, 500, 50,                 // 1 号正转 1 圈
//!     3200, PosMode::Relative, SyncMode::Immediate)?;
//! ```

use embassy_stm32::gpio::Output;
use embassy_stm32::mode::Blocking;
use embassy_stm32::usart::UartTx;
use embedded_io::Write;

// ============================================================
// 类型定义（类型安全枚举，替代 C 的魔数）
// ============================================================

/// 运动方向
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    /// 顺时针 / 正转
    Cw = 0,
    /// 逆时针 / 反转
    Ccw = 1,
}

/// 位置运动模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PosMode {
    /// 绝对位置模式（相对上一目标位置）
    Absolute = 0,
    /// 相对位置模式（增量运动，最常用）
    Relative = 1,
    /// 相对当前实时位置
    RelativeRealTime = 2,
}

/// 同步执行模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SyncMode {
    /// 立即执行
    Immediate = 0,
    /// 缓存命令，等待 `synchronous_motion()` 触发后统一执行
    Cached = 1,
}

/// 可读取的系统参数（共 18 种）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SysParam {
    /// 总线电压
    VBus = 5,
    /// 总线电流
    CBus = 6,
    /// 电机相电流
    CPhA = 7,
    /// 编码器原始值
    Enco = 8,
    /// 实时脉冲数
    ClkC = 9,
    /// 线性校准后的编码器值
    Encl = 10,
    /// 输入脉冲计数
    ClkI = 11,
    /// 电机目标位置
    TPos = 12,
    /// 实时设定的目标位置
    SPos = 13,
    /// 电机实时转速（RPM）
    Vel = 14,
    /// 电机实时位置（编码器角度，最常用）
    CPos = 15,
    /// 电机位置误差
    PErr = 16,
    /// 线圈/母线/电池电压（⚠️ Y42 专用）
    VBat = 17,
    /// 电机实时温度（⚠️ Y42 专用）
    Temp = 18,
    /// 电机状态标志位
    Flag = 19,
    /// IO 状态标志位
    OFlag = 20,
    /// 电机状态 + IO 状态标志位（⚠️ Y42 专用）
    OAf = 21,
    /// 引脚状态（⚠️ Y42 专用）
    Pin = 22,
}

/// 归零模式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OriginMode {
    /// 堵转 + 接近原点
    StallApproach = 0,
    /// 堵转触发归零
    Stall = 1,
    /// 堵转 + 限位触发归零
    StallLimit = 2,
    /// 堵转 + 限位 + 回原点
    StallLimitReturn = 3,
}

/// 堵转返回角度单位：0.1°
pub const SL_RP_UNIT: f32 = 0.1;

/// 位置值范围（编码器分辨率）
pub const POS_RANGE: u32 = 65536;

// ============================================================
// 常量
// ============================================================

/// 帧校验字节（默认值，Emm 固件出厂设置）
pub const CHECKSUM: u8 = 0x6B;

/// 广播地址（所有电机同时执行，无返回帧）
pub const BROADCAST_ADDR: u8 = 0;

/// 默认细分值下的每圈脉冲数（16细分 = 3200 脉冲/圈）
pub const PULSE_PER_REV: u32 = 3200;

/// 预定义的电机地址（1~4）
pub const MOTOR_1: u8 = 1;
pub const MOTOR_2: u8 = 2;
pub const MOTOR_3: u8 = 3;
pub const MOTOR_4: u8 = 4;

// ============================================================
// MotorBus — RS485 多电机总线
// ============================================================

/// RS485 电机总线控制器
///
/// 持有一路 RS485 半双工串口（USART4 阻塞模式）和方向控制引脚（DE），
/// 可挂载 **1~4 台** Emm_V5 闭环步进电机。
///
/// 所有控制方法通过 `addr` 参数指定目标电机（1~4），
/// 内部自动控制 DE 引脚完成 RS485 方向切换。
pub struct MotorBus {
    tx: UartTx<'static, Blocking>,
    de: Output<'static>,
}

impl MotorBus {
    // === 构造函数 ==============================================

    /// 创建电机总线实例
    ///
    /// - `tx`: USART4 阻塞发送端
    /// - `de`: RS485 方向控制引脚（高=发送, 低=接收）
    pub fn new(tx: UartTx<'static, Blocking>, de: Output<'static>) -> Self {
        Self { tx, de }
    }

    // === 内部工具方法 ==========================================

    /// 通过 RS485 发送完整帧（自动控制 DE 引脚）
    fn send(&mut self, data: &[u8]) -> Result<(), embassy_stm32::usart::Error> {
        self.de.set_high(); // 切换到发送模式
        let result = self.tx.write_all(data);
        self.de.set_low(); // 切回接收模式
        result
    }

    // ============================================================
    // 一、系统控制类（5 个函数）
    // ============================================================

    /// 触发编码器自动校准
    pub fn trigger_encoder_cal(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x06, 0x45, CHECKSUM];
        self.send(&cmd)
    }

    /// 复位电机（⚠️ 仅 Y42 可用，X42 调用无反应）
    pub fn reset_motor(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x08, 0x97, CHECKSUM];
        self.send(&cmd)
    }

    /// 当前位置清零（不存储到 Flash，断电后原点失效）
    pub fn reset_cur_pos_to_zero(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x0A, 0x6D, CHECKSUM];
        self.send(&cmd)
    }

    /// 清除堵转保护状态
    pub fn reset_clog_pro(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x0E, 0x52, CHECKSUM];
        self.send(&cmd)
    }

    /// 恢复出厂设置
    pub fn restore_motor(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x0F, 0x5F, CHECKSUM];
        self.send(&cmd)
    }

    // ============================================================
    // 二、运动控制类（7 个函数）
    // ============================================================

    /// 电机使能/失能控制
    ///
    /// - `state`: `true` = 使能，`false` = 失能
    pub fn en_control(
        &mut self,
        addr: u8,
        state: bool,
        sync: SyncMode,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0xF3, 0xAB, state as u8, sync as u8, CHECKSUM];
        self.send(&cmd)
    }

    /// 速度模式控制（持续旋转）
    ///
    /// - `vel`: 速度（RPM），范围 **0 ~ 5000**
    /// - `acc`: 加速度，范围 **0 ~ 255**（0 = 不加减速）
    pub fn vel_control(
        &mut self,
        addr: u8,
        dir: Direction,
        vel: u16,
        acc: u8,
        sync: SyncMode,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0xF6,
            dir as u8,
            (vel >> 8) as u8,
            (vel >> 0) as u8,
            acc,
            sync as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 位置模式控制（全参数）
    ///
    /// - `vel`: 速度（RPM），范围 **0 ~ 5000**
    /// - `acc`: 加速度，范围 **0 ~ 255**
    /// - `clk`: 脉冲数，16细分下 **3200 脉冲 = 1 圈**
    /// - `mode`: 运动模式（绝对/相对/相对实时）
    #[allow(clippy::too_many_arguments)]
    pub fn pos_control(
        &mut self,
        addr: u8,
        dir: Direction,
        vel: u16,
        acc: u8,
        clk: u32,
        mode: PosMode,
        sync: SyncMode,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0xFD,
            dir as u8,
            (vel >> 8) as u8,
            (vel >> 0) as u8,
            acc,
            (clk >> 24) as u8,
            (clk >> 16) as u8,
            (clk >> 8) as u8,
            (clk >> 0) as u8,
            mode as u8,
            sync as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 设置快速位置模式参数
    pub fn set_qpos_params(
        &mut self,
        addr: u8,
        vel: u16,
        acc: u8,
        mode: PosMode,
        sync: SyncMode,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0xF1,
            (vel >> 8) as u8,
            (vel >> 0) as u8,
            acc,
            mode as u8,
            sync as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 快速位置模式控制（需先调用 [`set_qpos_params`]）
    ///
    /// - `clk`: 脉冲数（**有符号**），正值=CW，负值=CCW
    pub fn qpos_control(&mut self, addr: u8, clk: i32) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0xFC,
            (clk >> 24) as u8,
            (clk >> 16) as u8,
            (clk >> 8) as u8,
            (clk >> 0) as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 紧急停止（不减速，立即刹停）
    pub fn stop_now(&mut self, addr: u8, sync: SyncMode) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0xFE, 0x98, sync as u8, CHECKSUM];
        self.send(&cmd)
    }

    /// 触发同步运动（执行所有 `Cached` 命令）
    pub fn synchronous_motion(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0xFF, 0x66, CHECKSUM];
        self.send(&cmd)
    }

    // ============================================================
    // 三、归零相关（7 个函数）
    // ============================================================

    /// 将当前位置设置为原点
    ///
    /// - `svf`: `true` = 存储到 Flash（断电保持），`false` = 仅内存
    pub fn origin_set_o(&mut self, addr: u8, svf: bool) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x93, 0x88, svf as u8, CHECKSUM];
        self.send(&cmd)
    }

    /// 触发归零动作
    pub fn origin_trigger_return(
        &mut self,
        addr: u8,
        o_mode: OriginMode,
        sync: SyncMode,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x9A, o_mode as u8, sync as u8, CHECKSUM];
        self.send(&cmd)
    }

    /// 强制中断并退出归零动作
    pub fn origin_interrupt(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x9C, 0x48, CHECKSUM];
        self.send(&cmd)
    }

    /// 读取归零参数
    pub fn origin_read_params(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x22, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改归零参数（全参数版本）
    #[allow(clippy::too_many_arguments)]
    pub fn origin_modify_params(
        &mut self,
        addr: u8,
        svf: bool,
        o_mode: OriginMode,
        o_dir: Direction,
        o_vel: u16,
        o_tm: u32,
        sl_vel: u16,
        sl_ma: u16,
        sl_ms: u16,
        potf: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x4B,
            svf as u8,
            o_mode as u8,
            o_dir as u8,
            (o_vel >> 8) as u8,
            (o_vel >> 0) as u8,
            (o_tm >> 24) as u8,
            (o_tm >> 16) as u8,
            (o_tm >> 8) as u8,
            (o_tm >> 0) as u8,
            (sl_vel >> 8) as u8,
            (sl_vel >> 0) as u8,
            (sl_ma >> 8) as u8,
            (sl_ma >> 0) as u8,
            (sl_ms >> 8) as u8,
            (sl_ms >> 0) as u8,
            potf as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取堵转返回角度
    pub fn origin_read_sl_rp(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x3F, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改堵转返回角度
    ///
    /// - `sl_rp`: 堵转返回角度，单位 0.1°
    pub fn origin_modify_sl_rp(
        &mut self,
        addr: u8,
        svf: bool,
        sl_rp: u16,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x5E,
            svf as u8,
            (sl_rp >> 8) as u8,
            (sl_rp >> 0) as u8,
            0x00,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    // ============================================================
    // 四、读取系统参数（1 个函数）
    // ============================================================

    /// 读取系统参数（单次查询）
    ///
    /// - `param`: 要读取的参数类型（见 [`SysParam`] 枚举）
    pub fn read_sys_params(
        &mut self,
        addr: u8,
        param: SysParam,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, param as u8, CHECKSUM];
        self.send(&cmd)
    }

    // ============================================================
    // 五、读写电机参数（18 个函数）
    // ============================================================

    /// 修改电机 ID 地址
    ///
    /// - `svf`: 是否存储到 Flash
    /// - `id`: 新地址，范围 **1~255**
    pub fn modify_motor_id(
        &mut self,
        addr: u8,
        svf: bool,
        id: u8,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x4C, 0xAE, svf as u8, id, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改细分值
    ///
    /// - `mstep`: 细分值，**默认 = 16**
    pub fn modify_micro_step(
        &mut self,
        addr: u8,
        svf: bool,
        mstep: u8,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x4D, 0x84, svf as u8, mstep, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改电机标志
    pub fn modify_pd_flag(&mut self, addr: u8, pdf: bool) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x4E, pdf as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改电机类型（⚠️ Y42 专用）
    ///
    /// - `mottype`: `false` = 0.9°, `true` = 1.8°（默认）
    pub fn modify_motor_type(
        &mut self,
        addr: u8,
        svf: bool,
        mottype: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x46, 0x91, svf as u8, mottype as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改固件类型（⚠️ Y42 专用）
    pub fn modify_firmware_type(
        &mut self,
        addr: u8,
        svf: bool,
        fwtype: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x46, 0x92, svf as u8, fwtype as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改控制模式（⚠️ Y42 专用）
    ///
    /// - `ctrl_mode`: `false` = 开环，`true` = 闭环 FOC（默认）
    pub fn modify_ctrl_mode(
        &mut self,
        addr: u8,
        svf: bool,
        ctrl_mode: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x46, 0x93, svf as u8, ctrl_mode as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改电机运动方向（⚠️ Y42 专用）
    pub fn modify_motor_dir(
        &mut self,
        addr: u8,
        svf: bool,
        dir: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x46, 0x94, svf as u8, dir as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改按键锁定功能（⚠️ Y42 专用）
    pub fn modify_lock_btn(
        &mut self,
        addr: u8,
        svf: bool,
        lock: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x46, 0x95, svf as u8, lock as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改速度值是否缩小 10 倍（⚠️ Y42 专用）
    pub fn modify_s_vel(
        &mut self,
        addr: u8,
        svf: bool,
        s_vel: bool,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x46, 0x96, svf as u8, s_vel as u8, 0x00, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改开环模式电流
    ///
    /// - `om_ma`: 开环模式电流，单位 mA
    pub fn modify_om_ma(
        &mut self,
        addr: u8,
        svf: bool,
        om_ma: u16,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x47,
            0x56,
            svf as u8,
            (om_ma >> 8) as u8,
            (om_ma >> 0) as u8,
            0x00,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 修改闭环模式电流
    ///
    /// - `foc_ma`: 闭环 FOC 模式电流，单位 mA
    pub fn modify_foc_ma(
        &mut self,
        addr: u8,
        svf: bool,
        foc_ma: u16,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x47,
            0x57,
            svf as u8,
            (foc_ma >> 8) as u8,
            (foc_ma >> 0) as u8,
            0x00,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取 PID 参数
    pub fn read_pid_params(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x21, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改 PID 参数
    #[allow(clippy::too_many_arguments)]
    pub fn modify_pid_params(
        &mut self,
        addr: u8,
        svf: bool,
        kp: u32,
        ki: u32,
        kd: u32,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x4A,
            svf as u8,
            (kp >> 24) as u8,
            (kp >> 16) as u8,
            (kp >> 8) as u8,
            (kp >> 0) as u8,
            (ki >> 24) as u8,
            (ki >> 16) as u8,
            (ki >> 8) as u8,
            (ki >> 0) as u8,
            (kd >> 24) as u8,
            (kd >> 16) as u8,
            (kd >> 8) as u8,
            (kd >> 0) as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取位置到达窗口（⚠️ Y42 专用）
    pub fn read_pos_window(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x3E, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改位置到达窗口（⚠️ Y42 专用）
    ///
    /// - `prw`: 位置到达窗口，默认值 = 8（即 0.8°），单位 0.1°
    pub fn modify_pos_window(
        &mut self,
        addr: u8,
        svf: bool,
        prw: u16,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x5D,
            svf as u8,
            (prw >> 8) as u8,
            (prw >> 0) as u8,
            0x00,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取过温过流保护参数（⚠️ Y42 专用）
    pub fn read_otocp(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x3D, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改过温过流保护参数（⚠️ Y42 专用）
    pub fn modify_otocp(
        &mut self,
        addr: u8,
        svf: bool,
        otp: u16,
        ocp: u16,
        time_ms: u16,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x5C,
            svf as u8,
            (otp >> 8) as u8,
            (otp >> 0) as u8,
            (ocp >> 8) as u8,
            (ocp >> 0) as u8,
            (time_ms >> 8) as u8,
            (time_ms >> 0) as u8,
            0x00,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取心跳保护时间（⚠️ Y42 专用）
    pub fn read_heart_protect(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x2A, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改心跳保护时间（⚠️ Y42 专用）
    ///
    /// - `hp`: 心跳保护时间，单位 ms
    pub fn modify_heart_protect(
        &mut self,
        addr: u8,
        svf: bool,
        hp: u32,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x5B,
            svf as u8,
            (hp >> 24) as u8,
            (hp >> 16) as u8,
            (hp >> 8) as u8,
            (hp >> 0) as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取积分限幅（⚠️ Y42 专用）
    pub fn read_integral_limit(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x44, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改积分限幅（⚠️ Y42 专用）
    pub fn modify_integral_limit(
        &mut self,
        addr: u8,
        svf: bool,
        il: u32,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x5F,
            svf as u8,
            (il >> 24) as u8,
            (il >> 16) as u8,
            (il >> 8) as u8,
            (il >> 0) as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    /// 读取 DMX512 协议参数（⚠️ Y42 专用）
    pub fn read_dmx512_params(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x41, CHECKSUM];
        self.send(&cmd)
    }

    /// 修改 DMX512 协议参数（⚠️ Y42 专用）
    #[allow(clippy::too_many_arguments)]
    pub fn modify_dmx512_params(
        &mut self,
        addr: u8,
        svf: bool,
        tch: u16,
        nch: u8,
        mode: u8,
        vel: u16,
        acc: u16,
        vel_step: u16,
        pos_step: u32,
    ) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [
            addr,
            0x40,
            svf as u8,
            (tch >> 8) as u8,
            (tch >> 0) as u8,
            nch,
            mode,
            (vel >> 8) as u8,
            (vel >> 0) as u8,
            (acc >> 8) as u8,
            (acc >> 0) as u8,
            (vel_step >> 8) as u8,
            (vel_step >> 0) as u8,
            (pos_step >> 24) as u8,
            (pos_step >> 16) as u8,
            (pos_step >> 8) as u8,
            (pos_step >> 0) as u8,
            CHECKSUM,
        ];
        self.send(&cmd)
    }

    // ============================================================
    // 六、读取综合信息（2 个函数）
    // ============================================================

    /// 读取系统状态参数
    pub fn read_system_state_params(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x43, 0x7A, CHECKSUM];
        self.send(&cmd)
    }

    /// 读取电机配置参数
    pub fn read_motor_conf_params(&mut self, addr: u8) -> Result<(), embassy_stm32::usart::Error> {
        let cmd = [addr, 0x42, 0x6C, CHECKSUM];
        self.send(&cmd)
    }
}
