//! 硬件初始化模块
//!
//! 负责 STM32F407VG 外设初始化和底盘上电使能。

use embassy_stm32::{
    bind_interrupts,
    gpio::{Level, Output, Speed},
    mode::{Async, Blocking},
    usart::{self, Uart, Config as UartConfig},
};
use embassy_time::Timer;

use crate::component::step_motor::emm_ware::ZdtEmmHandle;
use crate::system::chassis::mecanum::connect::MecanumChassisRs485Bus;
use crate::system::chassis::move_task::MotionGeometry;

// ━━━ USART1 中断 + DMA 绑定 ━━━
bind_interrupts!(struct IrqsUsart1 {
    USART1 => usart::InterruptHandler<embassy_stm32::peripherals::USART1>;
    DMA2_STREAM5 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA2_CH5>;
    DMA2_STREAM7 => embassy_stm32::dma::InterruptHandler<embassy_stm32::peripherals::DMA2_CH7>;
});

/// 底盘类型别名（泛型参数固化）
pub type Chassis =
    MecanumChassisRs485Bus<Uart<'static, Blocking>, Output<'static>, ZdtEmmHandle>;

// ═══════════════════════════════════════════════════════════
// 外设初始化
// ═══════════════════════════════════════════════════════════

/// 初始化所有硬件，返回 (底盘, PC串口)
pub fn init_hardware() -> (Chassis, Uart<'static, Async>) {
    let p = embassy_stm32::init(Default::default());

    defmt::info!("[HAL] STM32F407VG 初始化完成");

    // ① UART4 → RS485 电机总线（阻塞模式，只发不收）
    let uart4 = Uart::new_blocking(p.UART4, p.PA1, p.PA0, UartConfig::default()).unwrap();

    // ② RS485 方向控制引脚（PA2）
    let de = Output::new(p.PA2, Level::Low, Speed::High);

    // ③ USART1 → PC 串口通信（DMA 异步，PA9=TX, PA10=RX）
    let uart1 = Uart::new(
        p.USART1,
        p.PA10,
        p.PA9,
        p.DMA2_CH7,
        p.DMA2_CH5,
        IrqsUsart1,
        UartConfig::default(),
    )
    .unwrap();

    // ④ 创建麦克纳姆轮底盘（库版 API：直接传 UART + DE + 电机数组）
    let motors = [
        ZdtEmmHandle::new(1),
        ZdtEmmHandle::new(2),
        ZdtEmmHandle::new(3),
        ZdtEmmHandle::new(4),
    ];

    let geometry = MotionGeometry::new(
        48.0,  // 轮半径（mm）
        150.0, // 轮距（mm）
        16,    // 细分
        true,  // 1.8° 步进角
    );

    let chassis = MecanumChassisRs485Bus::new(uart4, de, motors, [true; 4], geometry);

    (chassis, uart1)
}

// ═══════════════════════════════════════════════════════════
// 底盘初始化
// ═══════════════════════════════════════════════════════════

/// 等待电机上电稳定后依次使能 4 台电机
pub async fn init_chassis(chassis: &mut Chassis) {
    defmt::info!("[INIT] 等待电机上电稳定（1s）...");
    Timer::after_millis(1000).await;

    defmt::info!("[INIT] 使能全部 4 台电机...");
    chassis
        .with_transmit(|base| base.enable_all())
        .unwrap();

    defmt::info!("[INIT] 4 台电机全部就绪！");

    // ── 上电自检：4个电机依次转动一圈 ──
    defmt::info!("[TEST] ════════════════════════════════════");
    defmt::info!("[TEST]  开始电机自检，请观察哪些电机在转");
    defmt::info!("[TEST] ════════════════════════════════════");

    for motor_id in 1..=4u8 {
        defmt::info!("[TEST] >>> 电机{} 正转一圈...", motor_id);
        match chassis.single_motor_move_immediate(motor_id, true, 3200) {
            Ok(_) => defmt::info!("[TEST] <<< 电机{} 命令已发送", motor_id),
            Err(e) => defmt::error!("[TEST] <<< 电机{} 发送失败: {:?}", motor_id, e),
        }
        Timer::after_millis(2000).await;
    }

    defmt::info!("[TEST] ════════════════════════════════════");
    defmt::info!("[TEST]  自检完成！请确认4个电机是否都转了");
    defmt::info!("[TEST] ════════════════════════════════════");
    defmt::info!("[HELP] ────────────────────────────────────────");
    defmt::info!("[HELP] 命令: <方向><距离>");
    defmt::info!("[HELP] F=前进 B=后退 L=左移 R=右移");
    defmt::info!("[HELP] A=左转 C=右转");
    defmt::info!("[HELP] LF/RF=左前/右前 LB/RB=左后/右后");
    defmt::info!("[HELP] 例: F100  = 前进 100mm");
    defmt::info!("[HELP]      A90   = 左转 90°");
    defmt::info!("[HELP]      LF100 = 左前斜向 100mm");
    defmt::info!("[HELP] ────────────────────────────────────────");
}
